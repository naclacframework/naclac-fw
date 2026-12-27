//! The accounts the delegation CPI needs beside the delegated account.

use {
    crate::{constants::DELEGATION_PROGRAM_ID},
    naclac_lang::prelude::*,
};

/// The delegation program, its records, and the buffer of one delegated account.
#[derive(Accounts)]
pub struct DelegationAccounts {
    /// SAFETY: created by the delegation CPI under this program's buffer seeds
    /// for the delegated account; the runtime rejects any other address.
    #[account(mut)]
    pub buffer: UncheckedAccount,

    /// SAFETY: written and validated by the delegation program.
    #[account(mut)]
    pub delegation_record: UncheckedAccount,

    /// SAFETY: written and validated by the delegation program.
    #[account(mut)]
    pub delegation_metadata: UncheckedAccount,

    /// SAFETY: only its address is read, as the delegated account's owner.
    #[account(address = crate::ID)]
    pub owner_program: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = DELEGATION_PROGRAM_ID)]
    pub delegation_program: UncheckedAccount,

    pub system_program: Program<System>,
}
