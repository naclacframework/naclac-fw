//! `undelegate_pool`: commits a delegated pool's final state to L1 and
//! returns it to this program.

use {
    crate::{
        constants::{MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID},
        errors::CustomError,
        state::Protocol,
    },
    ephemeral_rollups_pinocchio::instruction::commit_and_undelegate_accounts,
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct UndelegatePool {
    #[account(mut)]
    pub admin: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
        admin = admin @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,

    /// SAFETY: only forwarded to the magic program for commit and
    /// undelegation; never read or written here.
    #[account(mut)]
    pub pool: UncheckedAccount,

    /// SAFETY: written by the magic program during the commit.
    #[account(mut, address = MAGIC_CONTEXT_ID)]
    pub magic_context: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = MAGIC_PROGRAM_ID)]
    pub magic_program: UncheckedAccount,
}

/// Schedules the pool's commit and undelegation with the magic program.
pub fn undelegate_pool(ctx: Context<UndelegatePool>) -> Result {
    let accounts = &*ctx.accounts;

    commit_and_undelegate_accounts(
        &accounts.admin.to_unchecked_account().view,
        &[accounts.pool.view],
        &accounts.magic_context.view,
        &accounts.magic_program.view,
        None,
        None,
    )
}
