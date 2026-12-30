//! `CpiHandle` and `CpiHandleMut`: an account passed to a CPI, carrying a shared or an
//! exclusive borrow of it so the compiler enforces the runtime's aliasing rules.

use {
    crate::{
        prelude::{NaclacError, Result, UncheckedAccount},
        wrappers::ToAddress,
    },
    core::marker::PhantomData,
};

/// `lent` is the account whose exclusive data borrow is lent to this handle, or null. The CPI
/// borrow check skips the data only while `lent` is still `info`, which can be reassigned.
pub struct CpiHandle<'a> {
    pub info: UncheckedAccount,
    lent: *const (),
    pub _phantom: PhantomData<&'a ()>,
}

/// Dereferences to a [`CpiHandle`], so `&CpiHandleMut` is taken wherever `&CpiHandle` is.
pub struct CpiHandleMut<'a> {
    handle: CpiHandle<'a>,
    _phantom: PhantomData<&'a mut ()>,
}

impl<'a> core::ops::Deref for CpiHandleMut<'a> {
    type Target = CpiHandle<'a>;

    #[inline(always)]
    fn deref(&self) -> &CpiHandle<'a> {
        &self.handle
    }
}

impl CpiHandle<'_> {
    #[inline(always)]
    pub fn new(info: UncheckedAccount) -> Self {
        Self {
            info,
            lent: core::ptr::null(),
            _phantom: PhantomData,
        }
    }

    /// A handle whose account skips the CPI's data borrow check, for the derive to pass a loaded
    /// field that holds its own borrow.
    ///
    /// # Safety
    ///
    /// No reference to the account's data may be live while a CPI with this handle runs.
    #[doc(hidden)]
    #[inline(always)]
    pub unsafe fn new_lent(info: UncheckedAccount) -> Self {
        Self {
            info,
            lent: info.raw(),
            _phantom: PhantomData,
        }
    }

    /// An `AccountInfo` for library code that borrows the data itself. When this handle was lent
    /// a wrapper's borrow, the info gets a `RefCell` of its own, so those borrows succeed. Such an
    /// info must not be passed to a CPI, which would record a resize in the wrong `RefCell`.
    ///
    /// # Safety
    ///
    /// The info must not outlive this handle's borrow, and two infos made from handles lent the
    /// same borrow must not be alive together.
    #[cfg(not(feature = "pinocchio"))]
    #[doc(hidden)]
    pub unsafe fn to_readable_info<'info>(&self) -> solana_account_info::AccountInfo<'info> {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        let mut info = unsafe { self.info.to_lifetime() };
        if self.is_lent() {
            // SAFETY: the wrapper that lent its borrow is exclusively borrowed by this handle, so
            // the caller's one info holds the only reference to the data.
            let data = unsafe { &mut *self.info.data_raw() };
            info.data = alloc::rc::Rc::new(core::cell::RefCell::new(data));
        }
        info
    }

    #[inline(always)]
    fn is_lent(&self) -> bool {
        let account = self.info.raw();
        // SAFETY: it points to an account of the input, which is never at address zero. With this
        // the compiler drops the check for a handle it sees made without a borrow.
        unsafe { core::hint::assert_unchecked(!account.is_null()) };
        self.lent == account
    }

    /// Fails with `AccountBorrowFailed` if a CPI may not write to this account.
    #[cfg(feature = "pinocchio")]
    #[inline(always)]
    pub(crate) fn check_writable(&self) -> Result<()> {
        if self.is_lent() {
            return Ok(());
        }
        self.info.view.check_borrow_mut()
    }

    /// Fails with `AccountBorrowFailed` if a CPI may not write to this account.
    #[cfg(not(feature = "pinocchio"))]
    #[inline(always)]
    pub(crate) fn check_writable(&self) -> Result<()> {
        let lamports_free = self.info.lamports.try_borrow_mut().is_ok();
        if lamports_free && (self.is_lent() || self.info.data.try_borrow_mut().is_ok()) {
            return Ok(());
        }
        Err(crate::prelude::ProgramError::AccountBorrowFailed)
    }

    /// Whether a CPI may be given write access to this account: it is writable in the
    /// transaction, and any borrow held on it was lent to this handle.
    #[inline(always)]
    pub fn can_write(&self) -> bool {
        self.info.is_writable() && self.check_writable().is_ok()
    }
}

impl CpiHandleMut<'_> {
    #[inline(always)]
    pub fn new(info: UncheckedAccount) -> Self {
        Self {
            handle: CpiHandle::new(info),
            _phantom: PhantomData,
        }
    }

    /// A handle for `info` that is lent the exclusive borrow a wrapper holds on the account
    /// `held`.
    #[cfg(feature = "bytemuck")]
    #[inline(always)]
    pub(crate) fn lending(info: UncheckedAccount, held: &UncheckedAccount) -> Self {
        Self {
            handle: CpiHandle {
                info,
                lent: held.raw(),
                _phantom: PhantomData,
            },
            _phantom: PhantomData,
        }
    }

    /// A second handle for this account, which cannot be used until that one is gone.
    #[inline(always)]
    pub(crate) fn reborrow(&mut self) -> CpiHandleMut<'_> {
        CpiHandleMut {
            handle: self.handle,
            _phantom: PhantomData,
        }
    }

    /// This account as a `CpiHandle`, for a CPI that takes its accounts by reference.
    #[inline(always)]
    pub fn as_handle(&self) -> CpiHandle<'_> {
        self.handle
    }

    /// Resizes the account's data. Unlike `UncheckedAccount::resize`, this works on an account
    /// whose own wrapper holds its borrow.
    pub fn resize(self, new_len: usize) -> Result<()> {
        let handle = CpiHandle::from(self);
        if !handle.is_lent() && !handle.info.is_data_free() {
            return Err(NaclacError::InvalidRealloc.err(0));
        }
        // SAFETY: nothing refers to the data: it is unborrowed, or its borrow is lent to this
        // handle by a wrapper that stays exclusively borrowed while the handle lives. The account
        // comes from the entrypoint, as `UncheckedAccount::resize` also requires.
        unsafe { handle.info.resize_unchecked(new_len) }
    }
}

impl<'a> From<CpiHandleMut<'a>> for CpiHandle<'a> {
    #[inline(always)]
    fn from(handle: CpiHandleMut<'a>) -> Self {
        handle.handle
    }
}

impl<'a> Clone for CpiHandle<'a> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a> Copy for CpiHandle<'a> {}

pub trait ToCpiHandle<'a> {
    fn to_cpi_handle(&'a self) -> CpiHandle<'a>;
}

pub trait ToCpiHandleMut<'a> {
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a>;
}

impl<'a> ToCpiHandle<'a> for UncheckedAccount {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> CpiHandle<'a> {
        CpiHandle::new(*self)
    }
}

impl<'a> ToCpiHandleMut<'a> for UncheckedAccount {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a> {
        CpiHandleMut::new(*self)
    }
}

impl<'a> ToAddress for CpiHandle<'a> {
    #[inline(always)]
    fn address(&self) -> crate::prelude::Address {
        self.info.address()
    }
}

impl<'a> ToAddress for CpiHandleMut<'a> {
    #[inline(always)]
    fn address(&self) -> crate::prelude::Address {
        self.info.address()
    }
}

#[cfg(any(not(feature = "pinocchio"), feature = "wincode"))]
use alloc::boxed::Box;

#[cfg(any(not(feature = "pinocchio"), feature = "wincode"))]
impl<'a, T: ToCpiHandle<'a>> ToCpiHandle<'a> for Box<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> CpiHandle<'a> {
        (**self).to_cpi_handle()
    }
}

#[cfg(any(not(feature = "pinocchio"), feature = "wincode"))]
impl<'a, T: ToCpiHandleMut<'a>> ToCpiHandleMut<'a> for Box<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a> {
        (**self).to_cpi_handle_mut()
    }
}
