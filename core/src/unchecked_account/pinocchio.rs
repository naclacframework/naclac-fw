//! `UncheckedAccount` on the pinocchio runtime: a `Copy` handle around the loader's `AccountView`.

use {
    crate::{
        error::NaclacError,
        prelude::{Address, Result},
    },
    ::pinocchio::{account, AccountView},
};

pub type RefMut<'a> = account::RefMut<'a, [u8]>;

#[derive(Copy, Clone)]
#[repr(transparent)]
pub struct UncheckedAccount {
    pub view: AccountView,
}

impl core::ops::Deref for UncheckedAccount {
    type Target = AccountView;
    fn deref(&self) -> &Self::Target {
        &self.view
    }
}

impl UncheckedAccount {
    pub fn data_is_empty(&self) -> Result<bool> {
        Ok(self.view.data_len() == 0)
    }

    pub fn data_len(&self) -> Result<usize> {
        Ok(self.view.data_len())
    }

    pub fn owner(&self) -> Address {
        Address::from_address(self.view.owner())
    }

    pub fn lamports(&self) -> Result<u64> {
        Ok(self.view.lamports())
    }

    pub fn is_signer(&self) -> bool {
        self.view.is_signer()
    }

    pub fn is_writable(&self) -> bool {
        self.view.is_writable()
    }

    pub fn is_executable(&self) -> bool {
        self.view.executable()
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
        unsafe { self.view.borrow_unchecked() }
    }

    /// The account's data, read without taking a borrow. Fails if it is mutably borrowed.
    ///
    /// # Safety
    ///
    /// Nothing may write to the account's data while the slice is in use.
    #[doc(hidden)]
    #[inline(always)]
    pub unsafe fn read_data(&self) -> Result<&[u8]> {
        if self.view.check_borrow().is_err() {
            return Err(NaclacError::AccountBorrowFailed.err(0));
        }
        // SAFETY: no mutable borrow is held, and the caller guarantees that nothing writes.
        Ok(unsafe { self.view.borrow_unchecked() })
    }

    pub fn try_borrow_data(&self) -> Result<account::Ref<'_, [u8]>> {
        self.view
            .try_borrow()
            .map_err(|_| NaclacError::AccountBorrowFailed.err(0))
    }

    pub fn try_borrow_mut_data<'a>(&'a self) -> Result<RefMut<'a>> {
        let mut view = self.view;
        let guard = view
            .try_borrow_mut()
            .map_err(|_| NaclacError::AccountBorrowFailed.err(0))?;
        // SAFETY: the guard points into the loader's input buffer, not into `view`, which is only
        // a copy of the pointer to the account. The buffer outlives `self`.
        Ok(unsafe { core::mem::transmute::<RefMut<'_>, RefMut<'a>>(guard) })
    }

    /// Pointer to the account's data, read without a borrow check. It creates no reference, so it
    /// leaves every live borrow of the data valid.
    #[cfg(feature = "bytemuck")]
    #[inline(always)]
    pub(crate) fn data_raw(&self) -> *mut [u8] {
        let mut view = self.view;
        core::ptr::slice_from_raw_parts_mut(view.data_mut_ptr(), view.data_len())
    }

    /// The identity of the account this handle refers to.
    #[inline(always)]
    pub(crate) fn raw(&self) -> *const () {
        self.view.account_ptr().cast()
    }

    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        let mut view = self.view;
        let new_lamports = view
            .lamports()
            .checked_sub(amount)
            .ok_or(NaclacError::InsufficientFunds.err(0))?;
        view.set_lamports(new_lamports);
        Ok(())
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        let mut view = self.view;
        let new_lamports = view
            .lamports()
            .checked_add(amount)
            .ok_or(NaclacError::ArithmeticOverflow.err(0))?;
        view.set_lamports(new_lamports);
        Ok(())
    }

    /// Resizes data; `AccountView` is a `Copy` pointer, so mutating a copy updates the account.
    pub fn resize(&self, new_len: usize) -> Result<()> {
        let mut view = self.view;
        ::pinocchio::Resize::resize(&mut view, new_len)
            .map_err(|_| NaclacError::InvalidRealloc.err(0))
    }

    /// Whether no borrow of the account's data is held.
    #[inline(always)]
    pub(crate) fn is_data_free(&self) -> bool {
        self.view.check_borrow_mut().is_ok()
    }

    /// [`resize`](Self::resize) without the borrow check. Pointers into the data stay valid.
    ///
    /// # Safety
    ///
    /// No reference to the account's data may be live, and the account must come from the
    /// entrypoint, which leaves room after the data for it to grow.
    pub(crate) unsafe fn resize_unchecked(&self, new_len: usize) -> Result<()> {
        let mut view = self.view;
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        unsafe { ::pinocchio::Resize::resize_unchecked(&mut view, new_len) }
            .map_err(|_| NaclacError::InvalidRealloc.err(0))
    }

    pub fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}
