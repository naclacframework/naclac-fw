//! The accounts a permission CPI needs beside the permissioned bet.

use {
    crate::{constants::{MAGIC_ACCOUNT_VAULT_ID, PERMISSION_PROGRAM_ID}},
    naclac_lang::prelude::*,
};

/// A bet's permission account and the programs and vault that manage it.
#[derive(Accounts)]
pub struct PermissionAccounts {
    /// SAFETY: only forwarded to the permission program; never read here.
    #[account(mut)]
    pub permission: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: UncheckedAccount,

    /// SAFETY: only forwarded to the permission program; never read here.
    #[account(mut, address = MAGIC_ACCOUNT_VAULT_ID)]
    pub vault: UncheckedAccount,

    /// SAFETY: only forwarded to the permission program; never read here.
    pub magic_program: UncheckedAccount,
}
