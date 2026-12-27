//! The accounts of an admin-only treasury instruction.

use {
    crate::{state::Treasury},
    naclac_lang::prelude::*,
};

/// A treasury, writable only with its admin's signature.
#[derive(Accounts)]
pub struct AdminTreasuryAccounts {
    pub admin: Signer,

    #[account(mut, admin = admin)]
    pub treasury: Account<Treasury>,
}
