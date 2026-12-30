//! `CpiList`: the accounts of one CPI, each written once in the two records the runtime reads.

use {
    super::CpiSigner,
    crate::prelude::{Address, CpiHandle, NaclacError, Result},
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

/// The accounts of one CPI, appended into room the caller owns.
#[doc(hidden)]
pub struct CpiList<'r, 'a> {
    metas: &'r mut [MaybeUninit<CpiMeta<'a>>],
    infos: &'r mut [MaybeUninit<CpiInfo<'a>>],
    /// The first `len` entries of `metas` and of `infos` are written, and every account among
    /// them that is sent writable had no borrow but one lent to its handle.
    len: usize,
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
            len: 0,
        }
    }

    /// Appends an account. Fails when it is sent writable while borrowed, unless the borrow was
    /// lent to the handle, and when the room is full.
    #[inline(always)]
    pub fn push(
        &mut self,
        handle: &'a CpiHandle<'_>,
        is_writable: bool,
        is_signer: bool,
    ) -> Result<()> {
        if is_writable {
            handle.check_writable()?;
        }
        let (Some(meta), Some(info)) = (self.metas.get_mut(self.len), self.infos.get_mut(self.len))
        else {
            return Err(NaclacError::TooManyCpiAccounts.into());
        };
        write_account(meta, info, handle, is_writable, is_signer);
        self.len = self.len.wrapping_add(1);
        Ok(())
    }

    #[inline(always)]
    fn metas(&self) -> &[CpiMeta<'a>] {
        // SAFETY: the first `len` entries are written.
        unsafe { core::slice::from_raw_parts(self.metas.as_ptr().cast(), self.len) }
    }

    #[inline(always)]
    fn infos(&self) -> &[CpiInfo<'a>] {
        // SAFETY: the first `len` entries are written.
        unsafe { core::slice::from_raw_parts(self.infos.as_ptr().cast(), self.len) }
    }

    /// The accounts so far, each with whether it is sent writable and as a signer.
    pub fn sent(&self) -> impl Iterator<Item = (Address, bool, bool)> + '_ {
        self.metas().iter().map(read_meta)
    }

    /// Calls `program` with the accounts and `data`.
    ///
    /// # Safety
    ///
    /// No borrow of an account sent writable may have been taken since `push` checked it.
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
        // SAFETY: `push` checked the borrow of every account sent writable, the caller took none
        // since, and the two records of each account are at the same index.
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
    /// No borrow of an account sent writable may have been taken since `push` checked it.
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
#[inline(always)]
fn write_account<'a>(
    meta: &mut MaybeUninit<CpiMeta<'a>>,
    info: &mut MaybeUninit<CpiInfo<'a>>,
    handle: &'a CpiHandle<'_>,
    is_writable: bool,
    is_signer: bool,
) {
    let view = &handle.info.view;
    meta.write(CpiMeta(::pinocchio::instruction::InstructionAccount::new(
        view.address(),
        is_writable,
        is_signer,
    )));
    CpiInfo::init_from_account_view(view, info);
}

#[cfg(not(feature = "pinocchio"))]
#[inline(always)]
fn write_account<'a>(
    meta: &mut MaybeUninit<CpiMeta<'a>>,
    info: &mut MaybeUninit<CpiInfo<'a>>,
    handle: &'a CpiHandle<'_>,
    is_writable: bool,
    is_signer: bool,
) {
    let record = StableAccountMeta {
        pubkey: *handle.info.key,
        is_signer,
        is_writable,
    };
    meta.write(CpiMeta(record, PhantomData));
    copy_account_into(info, handle);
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
