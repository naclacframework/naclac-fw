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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    Shared,
    Exclusive,
    /// Holds no borrow: the account may be loaded through several `unsafe(alias)` fields.
    Aliased,
}

/// The borrow belongs to the account `header_ptr` points into. A wrapper's public `info` can be
/// reassigned, so no method may use the borrow for `info` without knowing they are the same.
pub(super) struct DataBorrow<T> {
    header_ptr: *mut T,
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
    /// Checks the stored bytes as a `T` and with `validate`, then takes the borrow. A failed load
    /// takes none.
    #[inline(always)]
    pub(super) fn load(
        info: &UncheckedAccount,
        access: Access,
        index: usize,
        validate: impl FnOnce(&[u8]) -> Result<()>,
    ) -> Result<Self> {
        if !runtime::is_free(info, access) {
            return Err(NaclacError::AccountBorrowFailed.err(index));
        }
        let header_ptr = header_of(info);
        // SAFETY: no exclusive borrow is held, and nothing below writes to the data.
        let data = unsafe { &*info.data_raw() };
        if T::load(data).is_err() {
            return Err(NaclacError::InvalidAccountDiscriminator.err(index));
        }
        T::check_stored(data)?;
        validate(data)?;
        // SAFETY: `is_free` accepted this access, and no borrow was taken since.
        unsafe { runtime::take(info, access) };
        Ok(Self { header_ptr, access })
    }

    /// The stored `T`, valid for the instruction: the runtime does not move account data during
    /// one.
    #[inline(always)]
    pub(super) fn header_ptr(&self) -> *mut T {
        self.header_ptr
    }

    /// The first byte of the held account's data.
    #[inline(always)]
    fn data_start(&self) -> *mut u8 {
        self.header_ptr
            .cast::<u8>()
            .wrapping_sub(T::DISCRIMINATOR.len())
    }

    #[inline(always)]
    fn holds(&self, info: &UncheckedAccount) -> bool {
        self.access != Access::Aliased && self.header_ptr == header_of(info)
    }

    /// The held account's data, or `None` when this wrapper holds no borrow. `info` is the
    /// wrapper's own.
    #[inline(always)]
    pub(super) fn data(&self, info: &UncheckedAccount) -> Option<&[u8]> {
        if self.access == Access::Aliased {
            return None;
        }
        // SAFETY: the held borrow excludes every writer but the wrapper itself, and the wrapper
        // needs `&mut self` to write.
        unsafe { runtime::held_data(self.data_start(), info) }
    }

    /// Panics on a wrapper that was loaded read-only: other shared borrows may be live.
    #[inline(always)]
    pub(super) fn assert_writable(&self) {
        if self.access == Access::Shared {
            loaded_read_only();
        }
    }

    /// A handle for `info` that lends it the exclusive borrow, when this holds one.
    #[inline(always)]
    pub(super) fn cpi_handle_mut(&mut self, info: UncheckedAccount) -> CpiHandleMut<'_> {
        if self.access == Access::Exclusive {
            // SAFETY: `load` took `data_start` from an entrypoint account.
            let held = unsafe { runtime::identity(self.data_start(), &info) };
            CpiHandleMut::lending(info, held)
        } else {
            CpiHandleMut::new(info)
        }
    }

    /// Runs `f` with the borrow of `info` released, then takes it again.
    #[inline(always)]
    pub(super) fn released<R>(
        &mut self,
        info: UncheckedAccount,
        f: impl FnOnce(&UncheckedAccount) -> R,
    ) -> R {
        if !self.holds(&info) {
            return f(&info);
        }
        let access = self.access;
        self.release(&info);
        let result = f(&info);
        if !runtime::is_free(&info, access) {
            still_borrowed();
        }
        // SAFETY: `is_free` just accepted this access.
        unsafe { runtime::take(&info, access) };
        *self = Self {
            header_ptr: header_of(&info),
            access,
        };
        result
    }

    /// Gives the borrow of `info` back, leaving this wrapper with none. The caller must not let
    /// the wrapper's `T` be used until it holds a borrow again.
    #[inline(always)]
    pub(super) fn release(&mut self, info: &UncheckedAccount) {
        if self.holds(info) {
            // SAFETY: `load` took this borrow, and `access` is cleared so it is released once.
            unsafe { runtime::release(info, self.access) };
            self.access = Access::Aliased;
        }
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
