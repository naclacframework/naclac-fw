//! `UncheckedAccount` on the solana runtime: a `Copy` handle to one input account, laid out
//! as the SDK's `AccountInfo`.

use crate::prelude::{Address, Result};

/// Mirrors `solana_account_info::AccountInfo`'s layout; field order must stay identical for CPI.
#[derive(Clone)]
#[repr(C)]
pub struct UncheckedAccountData {
    pub key: &'static Address,
    pub lamports: alloc::rc::Rc<core::cell::RefCell<&'static mut u64>>,
    pub data: alloc::rc::Rc<core::cell::RefCell<&'static mut [u8]>>,
    pub owner: &'static Address,
    pub _unused: u64,
    pub is_signer: bool,
    pub is_writable: bool,
    pub executable: bool,
}

/// `Copy` handle to an input account. Sound as `'static` because the entrypoint account list is
/// never freed during the program run.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct UncheckedAccount(pub(crate) &'static UncheckedAccountData);

impl core::ops::Deref for UncheckedAccount {
    type Target = UncheckedAccountData;
    #[inline(always)]
    fn deref(&self) -> &UncheckedAccountData {
        self.0
    }
}

impl UncheckedAccount {
    #[inline(always)]
    pub fn from_data(data: &'static UncheckedAccountData) -> Self {
        Self(data)
    }

    #[inline(always)]
    pub fn data_ref(&self) -> &'static UncheckedAccountData {
        self.0
    }
}

/// Returns leaked handles in order; allocates only when `accounts` is non-empty.
#[doc(hidden)]
#[inline(never)]
pub fn account_handles(accounts: &'static [UncheckedAccountData]) -> &'static [UncheckedAccount] {
    accounts
        .iter()
        .map(UncheckedAccount::from_data)
        .collect::<crate::prelude::Vec<UncheckedAccount>>()
        .leak()
}

impl UncheckedAccount {
    #[inline(always)]
    pub fn is_signer(&self) -> bool {
        self.0.is_signer
    }

    #[inline(always)]
    pub fn is_writable(&self) -> bool {
        self.0.is_writable
    }

    #[inline(always)]
    pub fn is_executable(&self) -> bool {
        self.0.executable
    }

    #[inline(always)]
    pub fn owner(&self) -> Address {
        *self.0.owner
    }

    pub fn data_is_empty(&self) -> Result<bool> {
        Ok(self.data_raw().is_empty())
    }

    pub fn data_len(&self) -> Result<usize> {
        Ok(self.data_raw().len())
    }

    /// Pointer to the account's data, read without a borrow check. It creates no reference, so it
    /// leaves every live borrow of the data valid.
    #[inline(always)]
    pub(crate) fn data_raw(&self) -> *mut [u8] {
        // SAFETY: the cell holds a `&mut [u8]`, which has the layout of `*mut [u8]`. Only
        // `resize` replaces it, and never while a borrow is live on this single thread.
        unsafe { *(self.data.as_ptr() as *const *mut [u8]) }
    }

    /// The identity of the account this handle refers to.
    #[inline(always)]
    pub(crate) fn raw(&self) -> *const () {
        (self.0 as *const UncheckedAccountData).cast()
    }

    /// The account's data, read without a borrow check, so also while a wrapper holds it
    /// borrowed.
    ///
    /// # Safety
    ///
    /// No reference that can write to the data may be live, and nothing may write to it, while
    /// the slice is in use.
    #[doc(hidden)]
    #[inline(always)]
    pub unsafe fn read_held_data(&self) -> &[u8] {
        // SAFETY: the caller guarantees that no reference can write to the data.
        unsafe { &*self.data_raw() }
    }

    /// The account's data, read without taking a borrow. Fails if it is mutably borrowed.
    ///
    /// # Safety
    ///
    /// Nothing may write to the account's data while the slice is in use.
    #[doc(hidden)]
    #[inline(always)]
    pub unsafe fn read_data(&self) -> Result<&[u8]> {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        match unsafe { self.data.try_borrow_unguarded() } {
            Ok(data) => Ok(data),
            Err(_) => Err(crate::error::NaclacError::AccountBorrowFailed.err(0)),
        }
    }

    pub fn try_borrow_data(
        &self,
    ) -> Result<core::cell::Ref<'_, [u8]>, solana_program_error::ProgramError> {
        self.data
            .try_borrow()
            .map(|r| core::cell::Ref::map(r, |d| &**d))
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    pub fn try_borrow_mut_data(
        &self,
    ) -> Result<core::cell::RefMut<'_, [u8]>, solana_program_error::ProgramError> {
        self.data
            .try_borrow_mut()
            .map(|r| core::cell::RefMut::map(r, |d| &mut **d))
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    /// # Safety
    ///
    /// Returned `AccountInfo` borrows the entrypoint account list and must not outlive the run.
    #[inline(always)]
    pub unsafe fn to_lifetime<'info>(&self) -> solana_account_info::AccountInfo<'info> {
        core::mem::transmute::<UncheckedAccountData, solana_account_info::AccountInfo<'info>>(
            self.0.clone(),
        )
    }

    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        let mut lamports = self
            .lamports
            .try_borrow_mut()
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))?;
        **lamports = lamports
            .checked_sub(amount)
            .ok_or(crate::error::NaclacError::InsufficientFunds.err(0))?;
        Ok(())
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        let mut lamports = self
            .lamports
            .try_borrow_mut()
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))?;
        **lamports = lamports
            .checked_add(amount)
            .ok_or(crate::error::NaclacError::ArithmeticOverflow.err(0))?;
        Ok(())
    }

    /// Inherent so `Deref` cannot reach the panicking SDK method; returns `AccountBorrowFailed`.
    pub fn lamports(&self) -> Result<u64> {
        self.lamports
            .try_borrow()
            .map(|lamports| **lamports)
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    pub fn assign(&self, new_owner: &Address) {
        unsafe {
            let solana_info = self.to_lifetime();
            solana_info.assign(core::mem::transmute::<&Address, &solana_address::Address>(
                new_owner,
            ));
        }
    }

    pub fn address(&self) -> Address {
        *self.key
    }

    /// Resizes account data via `solana_account_info::AccountInfo::resize`.
    pub fn resize(&self, new_len: usize) -> Result<()> {
        unsafe { self.to_lifetime().resize(new_len) }
            .map_err(|_| crate::error::NaclacError::InvalidRealloc.err(0))
    }

    /// Whether no borrow of the account's data is held.
    #[inline(always)]
    pub(crate) fn is_data_free(&self) -> bool {
        self.data.try_borrow_mut().is_ok()
    }

    /// [`resize`](Self::resize) without the borrow check. Pointers into the data stay valid.
    ///
    /// # Safety
    ///
    /// No reference to the account's data may be live, and the account must come from the
    /// entrypoint, which leaves room after the data for it to grow.
    pub(crate) unsafe fn resize_unchecked(&self, new_len: usize) -> Result<()> {
        let raw = self.data_raw();
        let old_len = raw.len();
        if new_len == old_len {
            return Ok(());
        }
        let info = self.0 as *const UncheckedAccountData as *const solana_account_info::AccountInfo;
        // SAFETY: `UncheckedAccountData` has `AccountInfo`'s layout, and the caller guarantees an
        // entrypoint account, whose original length is stored where this reads it.
        let original_len = unsafe { (*info).original_data_len() };
        if new_len.saturating_sub(original_len) > solana_account_info::MAX_PERMITTED_DATA_INCREASE {
            return Err(crate::error::NaclacError::InvalidRealloc.err(0));
        }
        let start = raw.cast::<u8>();
        let resized = core::ptr::slice_from_raw_parts_mut(start, new_len);
        // SAFETY: the serialized length is the 8 bytes before the data, the length check above
        // keeps the new end inside the region reserved for growth, and the caller guarantees
        // that no reference to the data is live.
        unsafe {
            start.sub(8).cast::<u64>().write(new_len as u64);
            if new_len > old_len {
                start
                    .add(old_len)
                    .write_bytes(0, new_len.wrapping_sub(old_len));
            }
            (self.data.as_ptr() as *mut *mut [u8]).write(resized);
        }
        Ok(())
    }
}
