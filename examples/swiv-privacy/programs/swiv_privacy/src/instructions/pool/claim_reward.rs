//! `claim_reward`: pays a scored bet its share of a resolved pool and closes
//! the bet and stake; the last claim also empties and closes the pool.

use {
    crate::{
        constants::SEED_POOL_VAULT,
        errors::CustomError,
        events::RewardClaimed,
        groups::BetPayoutAccounts,
        state::{Bet, BetStatus, Pool, PoolStatus, Protocol, Stake},
        utils::{
            pool::payout_amount,
            vault::{close_pool_account, empty_vault, pay_from_vault},
        },
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct ClaimReward {
    #[account(group)]
    pub payout: BetPayoutAccounts,
}

/// Pays a scored bet from the fixed settlement pot, independent of claim order.
pub fn claim_reward(ctx: Context<ClaimReward>) -> Result {
    let accounts = &mut ctx.accounts.payout;
    let pool = &accounts.pool;
    let bet = &accounts.bet;

    let pool_status = pool
        .status
        .get()
        .map_err(|_| CustomError::InvalidPoolStatus)?;
    require!(
        pool_status == PoolStatus::Resolved,
        CustomError::SettlementTooEarly
    );

    let bet_status = bet.status.get().map_err(|_| CustomError::InvalidBet)?;
    require!(
        bet_status == BetStatus::Resolved && bet.is_weight_added.get(),
        CustomError::NotCalculatedYet
    );

    let amount = payout_amount(
        pool.total_weight,
        pool.distributable_amount,
        bet.calculated_weight,
        accounts.stake.amount,
    )?;
    require!(
        amount <= pool.distributable_amount,
        CustomError::InsufficientLiquidity
    );

    pay_from_vault(
        &accounts.token_program,
        &accounts.pool,
        &mut accounts.pool_vault,
        &accounts.token_mint,
        &mut accounts.user_token_account,
        amount,
    )?;

    accounts.bet.status.set(BetStatus::Claimed);

    let pool = &mut accounts.pool;
    pool.remaining_participants = pool
        .remaining_participants
        .checked_sub(1)
        .ok_or(CustomError::MathOverflow)?;

    emit!(RewardClaimed {
        bet_address: accounts.bet.address(),
        user: accounts.user.address(),
        amount,
    });

    if accounts.pool.remaining_participants == 0 {
        empty_vault(
            &accounts.token_program,
            &accounts.pool,
            &mut accounts.pool_vault,
            &accounts.token_mint,
            &mut accounts.treasury_token_account,
            &mut accounts.sponsor,
        )?;
        close_pool_account(&mut accounts.pool,&accounts.sponsor)?;
    }

    Ok(())
}
