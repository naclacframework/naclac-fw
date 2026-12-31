//! `CpiList`: the accounts of one CPI, written straight into the records the runtime reads: one
//! for each place an account has in the instruction, and one for each account.

use {
    super::CpiSigner,
    crate::prelude::{Address, CpiHandle, NaclacError, Result, UncheckedAccount},
    core::mem::MaybeUninit,
};

#[cfg(not(feature = "pinocchio"))]
use {
    super::{
        solana::copy_account_into,
        stable::{invoke_signed_raw, StableAccountMeta, StableInstruction},
    },
    core::marker::PhantomData,
};

/// The record of an account's address and role.
#[cfg(feature = "pinocchio")]
#[repr(transparent)]
pub struct CpiMeta<'a>(::pinocchio::instruction::InstructionAccount<'a>);

/// The record of an account's address and role.
#[cfg(not(feature = "pinocchio"))]
#[repr(transparent)]
pub struct CpiMeta<'a>(StableAccountMeta, PhantomData<&'a ()>);

/// The record of where an account's data, lamports and owner are.
#[cfg(feature = "pinocchio")]
pub type CpiInfo<'a> = ::pinocchio::cpi::CpiAccount<'a>;

/// The record of where an account's data, lamports and owner are.
#[cfg(not(feature = "pinocchio"))]
pub type CpiInfo<'a> = solana_account_info::AccountInfo<'a>;

/// What another place of the same account in the instruction already does, so that this one need
/// not.
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Covered {
    /// It writes the account's [`CpiInfo`].
    pub info: bool,
    /// It is sent writable, so it checks the borrow.
    pub borrow_check: bool,
}

/// The accounts of one CPI, appended into room the caller owns.
#[doc(hidden)]
pub struct CpiList<'r, 'a> {
    metas: &'r mut [MaybeUninit<CpiMeta<'a>>],
    infos: &'r mut [MaybeUninit<CpiInfo<'a>>],
    /// The first `metas_len` entries of `metas` are written.
    metas_len: usize,
    /// The first `infos_len` entries of `infos` are written.
    infos_len: usize,
}

impl<'r, 'a> CpiList<'r, 'a> {
    #[inline(always)]
    pub fn new(
        metas: &'r mut [MaybeUninit<CpiMeta<'a>>],
        infos: &'r mut [MaybeUninit<CpiInfo<'a>>],
    ) -> Self {
        Self {
            metas,
            infos,
            metas_len: 0,
            infos_len: 0,
        }
    }

    /// Appends an account. Fails when it is sent writable while borrowed, unless the borrow was
    /// lent to the handle, and when the room is full. `covered` leaves out what another push of
    /// the same account does.
    #[inline(always)]
    pub fn push(
        &mut self,
        handle: &'a CpiHandle<'_>,
        is_writable: bool,
        is_signer: bool,
        covered: Covered,
    ) -> Result<()> {
        if is_writable && !covered.borrow_check {
            handle.check_writable()?;
        }
        let address = if covered.info {
            address_of(handle)
        } else {
            let Some(info) = self.infos.get_mut(self.infos_len) else {
                return Err(NaclacError::TooManyCpiAccounts.into());
            };
            self.infos_len = self.infos_len.wrapping_add(1);
            write_info(handle.info, info)
        };
        let Some(meta) = self.metas.get_mut(self.metas_len) else {
            return Err(NaclacError::TooManyCpiAccounts.into());
        };
        meta.write(CpiMeta::new(address, is_writable, is_signer));
        self.metas_len = self.metas_len.wrapping_add(1);
        Ok(())
    }

    #[inline(always)]
    fn metas(&self) -> &[CpiMeta<'a>] {
        // SAFETY: the first `metas_len` entries are written.
        unsafe { core::slice::from_raw_parts(self.metas.as_ptr().cast(), self.metas_len) }
    }

    /// The records of the accounts, in the order of the pushes that wrote them.
    #[inline(always)]
    pub fn infos(&self) -> &[CpiInfo<'a>] {
        // SAFETY: the first `infos_len` entries are written.
        unsafe { core::slice::from_raw_parts(self.infos.as_ptr().cast(), self.infos_len) }
    }

    /// The accounts so far, each with whether it is sent writable and as a signer.
    pub fn sent(&self) -> impl Iterator<Item = (Address, bool, bool)> + '_ {
        self.metas().iter().map(read_meta)
    }

    /// Calls `program` with the accounts and `data`.
    ///
    /// # Safety
    ///
    /// Every account sent writable was pushed at least once with its borrow checked, and no borrow
    /// of it was taken since.
    #[cfg(feature = "pinocchio")]
    #[inline(always)]
    pub unsafe fn invoke(
        &self,
        program: &CpiHandle<'_>,
        data: &[u8],
        signers: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        let metas = self.metas();
        // SAFETY: `CpiMeta` is `repr(transparent)` over `InstructionAccount`.
        let accounts = unsafe { core::slice::from_raw_parts(metas.as_ptr().cast(), metas.len()) };
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts,
            data,
        };
        // SAFETY: the caller upholds that no account sent writable is borrowed. The runtime finds
        // each account's info by its address, and refuses the call when one is missing.
        unsafe {
            ::pinocchio::cpi::invoke_signed_unchecked(
                &instruction,
                self.infos(),
                CpiSigner::as_pinocchio(signers),
            );
        }
        Ok(())
    }

    /// Calls `program` with the accounts and `data`.
    ///
    /// # Safety
    ///
    /// Every account sent writable was pushed at least once with its borrow checked, and no borrow
    /// of it was taken since.
    #[cfg(not(feature = "pinocchio"))]
    #[inline(always)]
    pub unsafe fn invoke(
        &self,
        program: &CpiHandle<'_>,
        data: &[u8],
        signers: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        let metas = self.metas();
        // SAFETY: `CpiMeta` is `repr(transparent)` over `StableAccountMeta`.
        let accounts = unsafe { core::slice::from_raw_parts(metas.as_ptr().cast(), metas.len()) };
        invoke_signed_raw(
            &StableInstruction::new(*program.info.key, accounts, data),
            self.infos(),
            CpiSigner::as_seed_slices(signers),
        )
    }
}

#[cfg(feature = "pinocchio")]
type RuntimeAddress = ::pinocchio::Address;
#[cfg(not(feature = "pinocchio"))]
type RuntimeAddress = Address;

impl<'a> CpiMeta<'a> {
    #[cfg(feature = "pinocchio")]
    #[inline(always)]
    fn new(address: &'a RuntimeAddress, is_writable: bool, is_signer: bool) -> Self {
        let record =
            ::pinocchio::instruction::InstructionAccount::new(address, is_writable, is_signer);
        Self(record)
    }

    #[cfg(not(feature = "pinocchio"))]
    #[inline(always)]
    fn new(address: &'a RuntimeAddress, is_writable: bool, is_signer: bool) -> Self {
        let record = StableAccountMeta {
            pubkey: *address,
            is_signer,
            is_writable,
        };
        Self(record, PhantomData)
    }
}

#[cfg(feature = "pinocchio")]
#[inline(always)]
fn address_of<'a>(handle: &'a CpiHandle<'_>) -> &'a RuntimeAddress {
    handle.info.view.address()
}

#[cfg(not(feature = "pinocchio"))]
#[inline(always)]
fn address_of<'a>(handle: &'a CpiHandle<'_>) -> &'a RuntimeAddress {
    handle.info.key
}

/// Writes the info of `account` and returns its address. Never inlined: it is the longest part of
/// a push, so a program holds it once.
#[cfg(feature = "pinocchio")]
#[inline(never)]
fn write_info<'a>(
    account: UncheckedAccount,
    info: &mut MaybeUninit<CpiInfo<'_>>,
) -> &'a RuntimeAddress {
    let info = info.as_mut_ptr().cast::<MaybeUninit<CpiInfo<'_>>>();
    // SAFETY: the pointer comes from a mutable reference and the types differ only in lifetime.
    // The record holds pointers into the input account, not a reference to `account`.
    CpiInfo::init_from_account_view(&account.view, unsafe { &mut *info });
    // SAFETY: the view points to an account of the input, which outlives every handle.
    unsafe { &(*account.view.account_ptr()).address }
}

/// Writes the info of `account` and returns its address. Never inlined: it is the longest part of
/// a push, so a program holds it once.
#[cfg(not(feature = "pinocchio"))]
#[inline(never)]
fn write_info(
    account: UncheckedAccount,
    info: &mut MaybeUninit<CpiInfo<'_>>,
) -> &'static RuntimeAddress {
    copy_account_into(info, &CpiHandle::new(account));
    account.data_ref().key
}

#[cfg(feature = "pinocchio")]
fn read_meta(meta: &CpiMeta<'_>) -> (Address, bool, bool) {
    let record = &meta.0;
    let address = Address::from_address(record.address);
    (address, record.is_writable, record.is_signer)
}

#[cfg(not(feature = "pinocchio"))]
fn read_meta(meta: &CpiMeta<'_>) -> (Address, bool, bool) {
    let record = &meta.0;
    (record.pubkey, record.is_writable, record.is_signer)
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/list.rs"]
mod tests;
