//! AMM add liquidity instruction.

use {
    crate::{
        errors::AmmError,
        events::LiquidityAdded,
        groups::LiquidityAccounts,
        state::pool_state::PoolState,
        math::process_add_liquidity_math,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct AddLiquidity {
    #[account(group)]
    pub liquidity: LiquidityAccounts,
}

pub fn add_liquidity(
    ctx: Context<AddLiquidity>,
    max_amount_a: u64,
    max_amount_b: u64,
    min_lp: u64,
) -> Result {
    let accounts = &mut ctx.accounts.liquidity;
    let x = accounts.vault_a.amount();
    let y = accounts.vault_b.amount();
    let lp_supply = accounts.lp_mint.supply();

    let (deposit_a, deposit_b, lp_to_mint) = process_add_liquidity_math(
        x,
        y,
        lp_supply,
        max_amount_a,
        max_amount_b,
    )?;
    require!(lp_to_mint >= min_lp, AmmError::SlippageExceeded);

    let token_a_decimals = accounts.token_a_mint.decimals();
    let token_b_decimals = accounts.token_b_mint.decimals();

    accounts.token_program_a.transfer_checked(
        TransferCheckedAccounts {
            from: &mut accounts.user_token_a,
            mint: &accounts.token_a_mint,
            to: &mut accounts.vault_a,
            authority: &accounts.user,
        },
        deposit_a,
        token_a_decimals,
    )?;

    accounts.token_program_b.transfer_checked(
        TransferCheckedAccounts {
            from: &mut accounts.user_token_b,
            mint: &accounts.token_b_mint,
            to: &mut accounts.vault_b,
            authority: &accounts.user,
        },
        deposit_b,
        token_b_decimals,
    )?;

    accounts.pool_state.with_signer_seeds(|signer_seeds| {
        accounts.lp_token_program.mint_to_signed(
            MintToAccounts {
                mint: &mut accounts.lp_mint,
                to: &mut accounts.user_lp,
                authority: &accounts.pool_state,
            },
            lp_to_mint,
            signer_seeds,
        )
    })?;

    emit!(LiquidityAdded {
        token_a_mint: accounts.pool_state.token_a_mint,
        token_b_mint: accounts.pool_state.token_b_mint,
        amount_a: deposit_a,
        amount_b: deposit_b,
        lp_minted: lp_to_mint,
    });

    Ok(())
}
