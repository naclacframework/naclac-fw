//! `finalize_weights`: closes scoring on a resolving pool, takes the protocol
//! fee and fixes the pot that claims are paid from.

use {
    crate::{
        constants::SEED_POOL_VAULT,
        errors::CustomError,
        state::{Pool, PoolStatus, Protocol},
        utils::vault::pay_from_vault,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct FinalizeWeights {
    pub admin: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        mut,
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
        stake_token_mint = token_mint @ CustomError::InvalidMint,
    )]
    pub pool: Account<Pool>,

    pub token_mint: Account<Mint>,

    #[account(
        mut,
        seeds = [SEED_POOL_VAULT, pool.address().as_ref()],
        bump,
        token::mint = token_mint,
        token::authority = pool,
    )]
    pub pool_vault: Account<TokenAccount>,

    #[account(
        mut,
        token::mint = token_mint,
        token::authority = protocol.treasury_wallet,
    )]
    pub treasury_token_account: Account<TokenAccount>,

    pub token_program: Program<Token>,
}

/// Finalizes fully scored pools and transfers the configured fee to the treasury.
pub fn finalize_weights(ctx: Context<FinalizeWeights>) -> Result {
    let accounts = &mut *ctx.accounts;
    let protocol = &accounts.protocol;
    let pool = &mut accounts.pool;

    let status = pool
        .status
        .get()
        .map_err(|_| CustomError::InvalidPoolStatus)?;
    require!(
        status == PoolStatus::Resolving,
        CustomError::SettlementTooEarly
    );
    require!(
        pool.weights_calculated_count == pool.total_participants,
        CustomError::WeightsIncomplete
    );

    let ready_at = pool
        .resolution_ts
        .checked_add(protocol.batch_settle_wait_duration)
        .ok_or(CustomError::MathOverflow)?;
    require!(
        Clock::get()?.unix_timestamp >= ready_at,
        CustomError::SettlementTooEarly
    );

    if pool.total_participants <= 1 {
        pool.total_weight = 0;
    }

    let total_assets = accounts.pool_vault.amount();
    let takes_fee =
        protocol.protocol_fee_bps > 0 && pool.total_participants > 1 && pool.total_weight > 0;
    let fee = if takes_fee {
        let amount = u128::from(total_assets)
            .checked_mul(u128::from(protocol.protocol_fee_bps))
            .ok_or(CustomError::MathOverflow)?
            / 10_000;
        u64::try_from(amount).map_err(|_| CustomError::MathOverflow)?
    } else {
        0
    };

    pay_from_vault(
        &accounts.token_program,
        &accounts.pool,
        &mut accounts.pool_vault,
        &accounts.token_mint,
        &mut accounts.treasury_token_account,
        fee,
    )?;

    let pool = &mut accounts.pool;
    pool.distributable_amount = total_assets
        .checked_sub(fee)
        .ok_or(CustomError::MathOverflow)?;
    pool.status.set(PoolStatus::Resolved);

    Ok(())
}
