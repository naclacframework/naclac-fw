//! `DataBorrow`: the borrow a zero-copy account wrapper holds on its account's data, so no other
//! borrow of the same bytes can be taken while the wrapper is in use.
//!
//! Dropping a wrapper does not release its borrow: the accounts an Accounts struct loads live
//! until the program exits. `Loaded` releases it for an account a handler loads itself.

#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

#[cfg(feature = "pinocchio")]
use self::pinocchio as runtime;
#[cfg(not(feature = "pinocchio"))]
use self::solana as runtime;
use crate::{
    prelude::{CpiHandleMut, NaclacError, Result, UncheckedAccount},
    wrappers::accounts::NaclacZeroCopy,
};

/// How a wrapper holds its account's data. Not an enum: a `Result` holding the wrapper would keep
/// its tag in the enum's unused values, and the compiler then builds each error in larger code.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Access(u8);

impl Access {
    pub(super) const SHARED: Self = Self(0);
    pub(super) const EXCLUSIVE: Self = Self(1);
    /// Holds no borrow: the account may be loaded through several `unsafe(alias)` fields.
    pub(super) const ALIASED: Self = Self(2);
}

/// Knows its account by itself: a wrapper's public `info` can be reassigned, so it does not say
/// which account the borrow is of.
pub(super) struct DataBorrow<T> {
    header_ptr: *mut T,
    source: runtime::Source,
    access: Access,
}

/// Where the `T` of `info`'s data starts.
#[inline(always)]
fn header_of<T: NaclacZeroCopy>(info: &UncheckedAccount) -> *mut T {
    info.data_raw()
        .cast::<u8>()
        .wrapping_add(T::DISCRIMINATOR.len())
        .cast()
}

impl<T: NaclacZeroCopy> DataBorrow<T> {
    /// Checks the data with `validate` and then as a `T`, and takes the borrow. A failed load takes
    /// none.
    #[inline(always)]
    pub(super) fn load(
        info: &UncheckedAccount,
        access: Access,
        index: usize,
        validate: impl FnOnce(&UncheckedAccount, &[u8], usize) -> Result<()>,
    ) -> Result<Self> {
        if !runtime::is_free(info, access) {
            return Err(NaclacError::AccountBorrowFailed.err(index));
        }
        // SAFETY: `is_free` accepted this access, so no exclusive borrow is held.
        unsafe {
            if T::SHARE_LOAD_CHECKS {
                Self::check_shared(*info, index, validate)?;
            } else {
                Self::check(*info, index, validate)?;
            }
        }
        // SAFETY: `is_free` accepted this access, and no borrow was taken since.
        unsafe { runtime::take(info, access) };
        Ok(Self {
            header_ptr: header_of(info),
            source: runtime::Source::of(info),
            access,
        })
    }

    /// [`check`](Self::check) as a call. It takes the handle by value and finds the data itself,
    /// so the caller keeps only the account in a register across it.
    ///
    /// # Safety
    ///
    /// As for `check`.
    #[inline(never)]
    unsafe fn check_shared(
        info: UncheckedAccount,
        index: usize,
        validate: impl FnOnce(&UncheckedAccount, &[u8], usize) -> Result<()>,
    ) -> Result<()> {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        unsafe { Self::check(info, index, validate) }
    }

    /// The checks of `load`.
    ///
    /// # Safety
    ///
    /// No exclusive borrow of the account's data may be held.
    #[inline(always)]
    unsafe fn check(
        info: UncheckedAccount,
        index: usize,
        validate: impl FnOnce(&UncheckedAccount, &[u8], usize) -> Result<()>,
    ) -> Result<()> {
        // SAFETY: the caller guarantees no exclusive borrow, and nothing below writes to the data.
        let data = unsafe { &*info.data_raw() };
        validate(&info, data, index)?;
        if T::load(data).is_err() {
            return Err(NaclacError::InvalidAccountDiscriminator.err(index));
        }
        T::check_stored(data)
    }

    /// The stored `T`, valid for the instruction: the runtime does not move account data during
    /// one.
    #[inline(always)]
    pub(super) fn header_ptr(&self) -> *mut T {
        self.header_ptr
    }

    #[inline(always)]
    pub(super) fn account(&self) -> UncheckedAccount {
        let data_start = self
            .header_ptr
            .cast::<u8>()
            .wrapping_sub(T::DISCRIMINATOR.len());
        // SAFETY: `load` made `header_ptr` and `source` from the same account.
        unsafe { self.source.account(data_start) }
    }

    /// The account's data, or `None` when this wrapper holds no borrow of it.
    #[inline(always)]
    pub(super) fn data(&self) -> Option<&[u8]> {
        if self.access == Access::ALIASED {
            return None;
        }
        // SAFETY: the held borrow excludes every writer but the wrapper itself, and the wrapper
        // needs `&mut self` to write.
        Some(unsafe { &*self.account().data_raw() })
    }

    /// Panics on a wrapper that was loaded read-only: other shared borrows may be live.
    #[inline(always)]
    pub(super) fn assert_writable(&self) {
        if self.access == Access::SHARED {
            loaded_read_only();
        }
    }

    /// A handle for `info`, lent the exclusive borrow when this holds one.
    #[inline(always)]
    pub(super) fn cpi_handle_mut(&mut self, info: UncheckedAccount) -> CpiHandleMut<'_> {
        if self.access == Access::EXCLUSIVE {
            CpiHandleMut::lending(info, &self.account())
        } else {
            CpiHandleMut::new(info)
        }
    }

    /// Runs `f` with the borrow released, then takes it again.
    #[inline(always)]
    pub(super) fn released<R>(&mut self, f: impl FnOnce(&UncheckedAccount) -> R) -> R {
        let account = self.account();
        let access = self.access;
        self.release();
        let result = f(&account);
        if !runtime::is_free(&account, access) {
            still_borrowed();
        }
        // SAFETY: `is_free` just accepted this access.
        unsafe { runtime::take(&account, access) };
        self.header_ptr = header_of(&account);
        self.access = access;
        result
    }

    /// Writes `value` over the stored `T`, discriminator included, and passes the exclusive borrow
    /// on to it. Bytes of the old `T` past the end of `value` are zeroed. Writes nothing when
    /// `value` is malformed or does not fit.
    #[inline(always)]
    pub(super) fn replace<U: NaclacZeroCopy>(
        &mut self,
        value: &U,
        index: usize,
    ) -> Result<DataBorrow<U>> {
        if self.access != Access::EXCLUSIVE {
            return Err(NaclacError::AccountBorrowFailed.err(index));
        }
        let bytes = bytemuck::bytes_of(value);
        U::validate_bytes(bytes)?;
        let account = self.account();
        // SAFETY: this wrapper holds the exclusive borrow, and `&mut self` means no reference
        // into the data is live.
        let data = unsafe { &mut *account.data_raw() };
        let old_end = T::DISCRIMINATOR.len() + core::mem::size_of::<T>();
        let new_end = U::DISCRIMINATOR.len() + bytes.len();
        let Some((stored, rest)) = data.split_at_mut_checked(new_end) else {
            return Err(NaclacError::AccountDataTooSmall.err(index));
        };
        let (discriminator, body) = stored.split_at_mut(U::DISCRIMINATOR.len());
        discriminator.copy_from_slice(U::DISCRIMINATOR);
        body.copy_from_slice(bytes);
        if let Some(freed) = rest.get_mut(..old_end.saturating_sub(new_end)) {
            freed.fill(0);
        }
        self.release();
        DataBorrow::load(&account, Access::EXCLUSIVE, index, U::validate_loaded)
    }

    /// Gives the borrow back, leaving this wrapper with none. The caller must not let the
    /// wrapper's `T` be used until it holds a borrow again.
    #[inline(always)]
    pub(super) fn release(&mut self) {
        // SAFETY: `load` took this borrow, and `access` is cleared so it is released once.
        unsafe { runtime::release(&self.account(), self.access) };
        self.access = Access::ALIASED;
    }
}

#[cold]
#[inline(never)]
fn loaded_read_only() -> ! {
    panic!(
        "Naclac Error: cannot write to an account loaded read-only. Mark the field `mut`, or load \
         it with `try_from_mut`."
    )
}

#[cold]
#[inline(never)]
fn still_borrowed() -> ! {
    panic!(
        "Naclac Error: `with_borrow_released` ended with the account's data still borrowed. Drop \
         every data guard before the closure returns."
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/wrappers/data_borrow.rs"]
mod tests;
