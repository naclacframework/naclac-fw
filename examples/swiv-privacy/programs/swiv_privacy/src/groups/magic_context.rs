//! The accounts that schedule a commit with the magic program.

use {
    crate::{constants::{MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID}},
    naclac_lang::prelude::*,
};

/// The magic program and the context account it writes scheduled commits to.
#[derive(Accounts)]
pub struct MagicContextAccounts {
    /// SAFETY: written by the magic program during the commit.
    #[account(mut, address = MAGIC_CONTEXT_ID)]
    pub magic_context: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = MAGIC_PROGRAM_ID)]
    pub magic_program: UncheckedAccount,
}
