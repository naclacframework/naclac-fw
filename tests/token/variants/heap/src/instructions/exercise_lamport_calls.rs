//! `unwrap_lamports` on a wrapped SOL account, then `withdraw_excess_lamports` on a token account
//! holding more than its rent.

use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct ExerciseLamportCalls {
    pub authority: Signer,

    /// SAFETY: validated by the token program in the calls below.
    #[account(mut)]
    pub wrapped: UncheckedAccount,

    /// SAFETY: validated by the token program in the calls below.
    #[account(mut)]
    pub vault: UncheckedAccount,

    /// SAFETY: only receives lamports.
    #[account(mut)]
    pub destination: UncheckedAccount,

    pub token_program: Interface<TokenInterface>,
}

pub fn exercise_lamport_calls(ctx: Context<ExerciseLamportCalls>, partial: u64) -> Result {
    ctx.accounts.token_program.sync_native(SyncNativeAccounts {
        native_token: &mut ctx.accounts.wrapped,
    })?;

    for amount in [Some(partial), None] {
        ctx.accounts.token_program.unwrap_lamports(
            UnwrapLamportsAccounts {
                source: &mut ctx.accounts.wrapped,
                destination: &mut ctx.accounts.destination,
                authority: &ctx.accounts.authority,
            },
            amount,
        )?;
    }

    ctx.accounts
        .token_program
        .withdraw_excess_lamports(WithdrawExcessLamportsAccounts {
            source: &mut ctx.accounts.vault,
            destination: &mut ctx.accounts.destination,
            authority: &ctx.accounts.authority,
        })?;

    Ok(())
}
