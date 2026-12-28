//! `mint_to_checked`, `approve_checked` and `burn_checked`, which either token program accepts
//! only with the mint's own decimals.

use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct ExerciseCheckedCalls {
    pub authority: Signer,

    /// SAFETY: validated by the token program in the calls below.
    #[account(mut)]
    pub mint: UncheckedAccount,

    /// SAFETY: validated by the token program in the calls below.
    #[account(mut)]
    pub vault: UncheckedAccount,

    /// SAFETY: only used as an address, as the approved delegate.
    pub delegate: UncheckedAccount,

    pub token_program: Interface<TokenInterface>,
}

pub fn exercise_checked_calls(ctx: Context<ExerciseCheckedCalls>, decimals: u8) -> Result {
    ctx.accounts.token_program.mint_to_checked(
        MintToAccounts {
            mint: &mut ctx.accounts.mint,
            to: &mut ctx.accounts.vault,
            authority: &ctx.accounts.authority,
        },
        500,
        decimals,
    )?;

    ctx.accounts.token_program.approve_checked(
        ApproveCheckedAccounts {
            to: &mut ctx.accounts.vault,
            mint: &ctx.accounts.mint,
            delegate: &ctx.accounts.delegate,
            authority: &ctx.accounts.authority,
        },
        200,
        decimals,
    )?;

    ctx.accounts.token_program.burn_checked(
        BurnAccounts {
            mint: &mut ctx.accounts.mint,
            from: &mut ctx.accounts.vault,
            authority: &ctx.accounts.authority,
        },
        100,
        decimals,
    )?;

    Ok(())
}
