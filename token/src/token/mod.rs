//! # SPL Token & Token-2022 CPI Abstractions
//!
//! Provides a unified interface for interacting with SPL Token programs across both
//! standard Solana and Pinocchio, using borrow-checked CPI handles. One file per
//! token instruction; the `*Accounts` bundles and the `TokenCpi` trait live in their
//! own files.
//!
//! The CPI functions in the instruction files do not check their `program`
//! handle, so they stay inside this crate. `TokenCpi` is the public way in: it
//! exists only on account types that verified the program when they loaded.

mod accounts;
mod approve;
mod approve_checked;
mod batch;
mod burn;
mod burn_checked;
mod close_account;
mod freeze_account;
mod initialize_account;
mod initialize_mint;
pub(crate) mod invoke;
mod mint_to;
mod mint_to_checked;
mod revoke;
mod set_authority;
mod sync_native;
mod thaw_account;
mod token_cpi;
mod transfer_checked;
mod unwrap_lamports;
mod withdraw_excess_lamports;

pub use crate::state::{Mint, TokenAccount};
pub use {accounts::*, batch::*, set_authority::*, sync_native::*, token_cpi::*};

pub(crate) use {
    approve::*, approve_checked::*, burn::*, burn_checked::*, close_account::*, freeze_account::*,
    initialize_account::*, initialize_mint::*, mint_to::*, mint_to_checked::*, revoke::*,
    thaw_account::*, transfer_checked::*, unwrap_lamports::*, withdraw_excess_lamports::*,
};
