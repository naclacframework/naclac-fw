//! The CPI shared by every instruction in this crate, with one body per
//! runtime. Each caller lists its instruction accounts and its CPI handles in
//! the same order; on pinocchio that is what lets the send go through
//! naclac-core's borrow-checked invoke without the per-account address
//! comparison, and on Solana it is the role each handle plays in the
//! instruction. The instruction data is encoded by hand on both runtimes.
//!
//! Nothing here checks that `program` is the Token or Token-2022 program. Every
//! caller in this crate takes it from a `Program<Token>`, `Program<Token2022>`
//! or `Interface<TokenInterface>`, which verified it when the accounts loaded,
//! or checks the address first.
//!
//! The `_signed` functions are never inlined, so a call with signers and one
//! without share one copy of the instruction.

#[cfg(not(feature = "pinocchio"))]
use crate::{
    cpi::{invoke_signed_paired, CpiAccount},
    prelude::{CpiHandle, CpiSigner, Result},
    wrappers::ToAddress,
};
#[cfg(feature = "pinocchio")]
use {
    crate::prelude::{CpiHandle, CpiSigner, Result},
    pinocchio::{instruction::InstructionAccount, Address},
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
pub(super) const APPROVE_CHECKED: u8 = 13;
pub(super) const MINT_TO_CHECKED: u8 = 14;
pub(super) const BURN_CHECKED: u8 = 15;
pub(super) const SYNC_NATIVE: u8 = 17;
pub(super) const INITIALIZE_ACCOUNT3: u8 = 18;
pub(super) const INITIALIZE_MINT2: u8 = 20;
pub(super) const WITHDRAW_EXCESS_LAMPORTS: u8 = 38;
pub(super) const UNWRAP_LAMPORTS: u8 = 45;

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

/// An amount with the decimals the mint must have.
#[derive(Copy, Clone, Debug)]
pub(crate) struct CheckedAmount {
    pub amount: u64,
    pub decimals: u8,
}

/// `[discriminator, amount, decimals]` with the amount little-endian.
#[inline(always)]
pub(crate) fn checked_amount_data(discriminator: u8, checked: CheckedAmount) -> [u8; 10] {
    let CheckedAmount { amount, decimals } = checked;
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
        decimals,
    ]
}

/// How an account takes part in a token instruction. A signer is the authority
/// of a single-owner (non-multisig) call, or the account paying for it.
#[derive(Clone, Copy)]
pub(crate) enum Role {
    Writable,
    WritableSigner,
    Readonly,
    ReadonlySigner,
}

#[cfg(not(feature = "pinocchio"))]
impl Role {
    /// `(is_signer, is_writable)`.
    pub(crate) fn flags(self) -> (bool, bool) {
        match self {
            Role::Writable => (false, true),
            Role::WritableSigner => (true, true),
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

#[cfg(feature = "pinocchio")]
impl Role {
    #[inline(always)]
    fn meta(self, address: &Address) -> InstructionAccount<'_> {
        match self {
            Role::Writable => InstructionAccount::writable(address),
            Role::WritableSigner => InstructionAccount::writable_signer(address),
            Role::Readonly => InstructionAccount::readonly(address),
            Role::ReadonlySigner => InstructionAccount::readonly_signer(address),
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

/// The same call on either runtime, for code with one body for both.
#[cfg(not(feature = "pinocchio"))]
#[inline(always)]
pub(crate) fn send<const N: usize>(
    program: CpiHandle<'_>,
    accounts: [(CpiHandle<'_>, Role); N],
    data: &[u8],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    invoke(program, accounts, data, signer_seeds)
}

/// The same call on either runtime, for code with one body for both.
#[cfg(feature = "pinocchio")]
#[inline(always)]
pub(crate) fn send<const N: usize>(
    program: CpiHandle<'_>,
    accounts: [(CpiHandle<'_>, Role); N],
    data: &[u8],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let handles = accounts.map(|(handle, _)| handle);
    let metas: [InstructionAccount<'_>; N] =
        core::array::from_fn(|i| accounts[i].1.meta(handles[i].info.view.address()));
    invoke(&program, &metas, &handles, data, signer_seeds)
}

/// Sends `data` with `handles[i]` taking the role `roles[i]`.
#[inline(always)]
pub(crate) fn send_as<const N: usize>(
    program: CpiHandle<'_>,
    handles: [CpiHandle<'_>; N],
    roles: [Role; N],
    data: &[u8],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let accounts: [(CpiHandle<'_>, Role); N] = core::array::from_fn(|i| (handles[i], roles[i]));
    send(program, accounts, data, signer_seeds)
}

/// [`send`] for an account count known at run time: the first `count` of
/// `accounts`. It allocates on Solana, so use `send` where the count is fixed.
#[cfg(not(feature = "pinocchio"))]
pub(crate) fn send_counted<const N: usize>(
    program: CpiHandle<'_>,
    accounts: &[(CpiHandle<'_>, Role); N],
    count: usize,
    data: &[u8],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let accounts = &accounts[..count];
    let instruction = solana_instruction::Instruction {
        program_id: program.address(),
        accounts: accounts
            .iter()
            .map(|(handle, role)| {
                let (is_signer, is_writable) = role.flags();
                solana_instruction::AccountMeta {
                    pubkey: handle.address(),
                    is_signer,
                    is_writable,
                }
            })
            .collect(),
        data: data.into(),
    };
    let mut handles = crate::prelude::Vec::with_capacity(count + 1);
    handles.extend(accounts.iter().map(|(handle, _)| *handle));
    handles.push(program);
    crate::cpi::invoke_signed(&instruction, &handles, signer_seeds)
}

/// [`send`] for an account count known at run time: the first `count` of
/// `accounts`.
#[cfg(feature = "pinocchio")]
pub(crate) fn send_counted<const N: usize>(
    program: CpiHandle<'_>,
    accounts: &[(CpiHandle<'_>, Role); N],
    count: usize,
    data: &[u8],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let handles: [CpiHandle<'_>; N] = core::array::from_fn(|i| accounts[i].0);
    let metas: [InstructionAccount<'_>; N] =
        core::array::from_fn(|i| accounts[i].1.meta(handles[i].info.view.address()));
    let instruction = pinocchio::instruction::InstructionView {
        program_id: program.info.view.address(),
        accounts: &metas[..count],
        data,
    };
    crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles[..count], signer_seeds)
}

#[cfg(kani)]
#[path = "../../kani/token/invoke.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/token/invoke.rs"]
mod tests;
