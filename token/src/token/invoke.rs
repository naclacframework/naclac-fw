//! The CPI shared by the instruction files in this folder, with one body per
//! runtime. Each file lists its instruction accounts and its CPI handles in the
//! same order; on pinocchio that is what lets the send go through
//! naclac-core's borrow-checked invoke without the per-account address
//! comparison, and on Solana it is the role each handle plays in the
//! instruction. The instruction data is encoded by hand on both runtimes, from
//! the discriminators below.
//!
//! Nothing here checks that `program` is the Token or Token-2022 program: the
//! `Program<Token>`, `Program<Token2022>` and `Interface<TokenInterface>`
//! wrappers verify it once when the accounts load, and every `TokenCpi` call
//! takes its program from one of them. Callers of the free functions that pass
//! any other handle must verify it themselves.
//!
//! The `_signed` functions are never inlined, so a call with signers and one
//! without share one copy of the instruction.

#[cfg(not(feature = "pinocchio"))]
use crate::{
    cpi::{invoke_signed_paired, CpiAccount},
    prelude::{CpiHandle, CpiSigner, Result},
};
#[cfg(feature = "pinocchio")]
use {
    crate::prelude::{CpiHandle, CpiSigner, Result},
    pinocchio::instruction::InstructionAccount,
};

pub(super) const APPROVE: u8 = 4;
pub(super) const REVOKE: u8 = 5;
pub(super) const SET_AUTHORITY: u8 = 6;
pub(super) const MINT_TO: u8 = 7;
pub(super) const BURN: u8 = 8;
pub(super) const CLOSE_ACCOUNT: u8 = 9;
pub(super) const FREEZE_ACCOUNT: u8 = 10;
pub(super) const THAW_ACCOUNT: u8 = 11;
pub(super) const TRANSFER_CHECKED: u8 = 12;
pub(super) const SYNC_NATIVE: u8 = 17;
pub(super) const INITIALIZE_ACCOUNT3: u8 = 18;
pub(super) const INITIALIZE_MINT2: u8 = 20;

/// Sends `data` to `program` with `accounts`, whose entry `i` must be the
/// account of `handles[i]`.
#[cfg(feature = "pinocchio")]
#[inline(always)]
pub(super) fn invoke<const N: usize>(
    program: &CpiHandle<'_>,
    accounts: &[InstructionAccount<'_>; N],
    handles: &[CpiHandle<'_>; N],
    data: &[u8],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    crate::cpi::invoke_signed_pinocchio_paired_array(program, accounts, handles, data, signer_seeds)
}

/// `[discriminator, amount]` with the amount little-endian.
#[inline(always)]
pub(super) fn amount_data(discriminator: u8, amount: u64) -> [u8; 9] {
    let amount = amount.to_le_bytes();
    [
        discriminator,
        amount[0],
        amount[1],
        amount[2],
        amount[3],
        amount[4],
        amount[5],
        amount[6],
        amount[7],
    ]
}

/// How an account takes part in a token instruction on the Solana runtime.
/// `ReadonlySigner` is the authority of a single-owner (non-multisig) call.
#[cfg(not(feature = "pinocchio"))]
#[derive(Clone, Copy)]
pub(super) enum Role {
    Writable,
    Readonly,
    ReadonlySigner,
}

#[cfg(not(feature = "pinocchio"))]
impl Role {
    /// `(is_signer, is_writable)`.
    fn flags(self) -> (bool, bool) {
        match self {
            Role::Writable => (false, true),
            Role::Readonly => (false, false),
            Role::ReadonlySigner => (true, false),
        }
    }

    #[inline(always)]
    fn account(self, handle: CpiHandle<'_>) -> CpiAccount<'_> {
        let (is_signer, is_writable) = self.flags();
        CpiAccount {
            handle,
            is_signer,
            is_writable,
        }
    }
}

/// Sends `data` to `program` with `accounts` in the order and roles given.
#[cfg(not(feature = "pinocchio"))]
#[inline(always)]
pub(super) fn invoke<const N: usize>(
    program: CpiHandle<'_>,
    accounts: [(CpiHandle<'_>, Role); N],
    data: &[u8],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let accounts = accounts.map(|(handle, role)| role.account(handle));
    invoke_signed_paired(program, &accounts, data, signer_seeds)
}

#[cfg(kani)]
#[path = "../../kani/token/invoke.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/token/invoke.rs"]
mod tests;
