//! AMM remove liquidity instruction.

use {
    crate::{
        errors::AmmError,
        events::LiquidityRemoved,
        groups::LiquidityAccounts,
        state::pool_state::PoolState,
        math::process_remove_liquidity_math,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct RemoveLiquidity {
    #[account(group)]
    pub liquidity: LiquidityAccounts,
}

pub fn remove_liquidity(
    ctx: Context<RemoveLiquidity>,
    lp_amount: u64,
    min_amount_a: u64,
    min_amount_b: u64,
) -> Result {
    let accounts = &mut ctx.accounts.liquidity;
    let x = accounts.vault_a.amount();
    let y = accounts.vault_b.amount();
    let lp_supply = accounts.lp_mint.supply();

    let (amount_a, amount_b) = process_remove_liquidity_math(
        x,
        y,
        lp_supply,
        lp_amount,
    )?;
    require!(
        amount_a >= min_amount_a && amount_b >= min_amount_b,
        AmmError::SlippageExceeded
    );

    accounts.lp_token_program.burn(
        BurnAccounts {
            mint: &mut accounts.lp_mint,
            from: &mut accounts.user_lp,
            authority: &accounts.user,
        },
        lp_amount,
    )?;

    let token_a_decimals = accounts.token_a_mint.decimals();
    let token_b_decimals = accounts.token_b_mint.decimals();

    accounts.pool_state.with_signer_seeds(|signer_seeds| {
        accounts.token_program_a.transfer_checked_signed(
            TransferCheckedAccounts {
                from: &mut accounts.vault_a,
                mint: &accounts.token_a_mint,
                to: &mut accounts.user_token_a,
                authority: &accounts.pool_state,
            },
            amount_a,
            token_a_decimals,
            signer_seeds,
        )?;

        accounts.token_program_b.transfer_checked_signed(
            TransferCheckedAccounts {
                from: &mut accounts.vault_b,
                mint: &accounts.token_b_mint,
                to: &mut accounts.user_token_b,
                authority: &accounts.pool_state,
            },
            amount_b,
            token_b_decimals,
            signer_seeds,
        )
    })?;

    emit!(LiquidityRemoved {
        token_a_mint: accounts.pool_state.token_a_mint,
        token_b_mint: accounts.pool_state.token_b_mint,
        amount_a,
        amount_b,
        lp_burned: lp_amount,
    });

    Ok(())
}
