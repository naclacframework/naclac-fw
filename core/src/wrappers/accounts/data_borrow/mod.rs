//! `DataBorrow`: the borrow a zero-copy account wrapper holds on its account's data for as long
//! as it lives, so no other borrow of the same bytes can be taken while the wrapper is in use.

#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

#[cfg(feature = "pinocchio")]
pub(super) use self::pinocchio::DataBorrow;
#[cfg(not(feature = "pinocchio"))]
pub(super) use self::solana::DataBorrow;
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

impl DataBorrow {
    /// Takes the borrow, then checks the stored bytes as a `T` and with `validate`. The returned
    /// pointer stays valid for the instruction: the runtime does not move account data during one.
    #[inline(always)]
    pub(super) fn load<T: NaclacZeroCopy>(
        info: &UncheckedAccount,
        access: Access,
        index: usize,
        validate: impl FnOnce(&[u8]) -> Result<()>,
    ) -> Result<(Self, *mut T)> {
        let borrow =
            Self::acquire(info, access).map_err(|_| NaclacError::AccountBorrowFailed.err(index))?;
        let raw = info.data_raw();
        // SAFETY: `acquire` found no exclusive borrow, and nothing below can start one.
        let data = unsafe { &*raw };
        if T::load(data).is_err() {
            return Err(NaclacError::InvalidAccountDiscriminator.err(index));
        }
        T::check_stored(data)?;
        validate(data)?;
        // SAFETY: `T::load` checked that the data is longer than the discriminator.
        let header_ptr = unsafe { raw.cast::<u8>().add(T::DISCRIMINATOR.len()) } as *mut T;
        Ok((borrow, header_ptr))
    }

    /// The account's data, or `None` when this wrapper holds no borrow of it.
    #[inline(always)]
    pub(super) fn data(&self) -> Option<&[u8]> {
        if self.access() == Access::Aliased {
            return None;
        }
        // SAFETY: the held borrow excludes every writer but the wrapper itself, and the wrapper
        // needs `&mut self` to write.
        Some(unsafe { &*self.account().data_raw() })
    }

    /// Panics on a wrapper that was loaded read-only: other shared borrows may be live.
    #[inline(always)]
    pub(super) fn assert_writable(&self) {
        if self.access() == Access::Shared {
            loaded_read_only();
        }
    }

    /// A handle for `info` that lends it the exclusive borrow, when this is one.
    #[inline(always)]
    pub(super) fn cpi_handle_mut(&mut self, info: UncheckedAccount) -> CpiHandleMut<'_> {
        if self.access() == Access::Exclusive {
            CpiHandleMut::lending(info, &self.account())
        } else {
            CpiHandleMut::new(info)
        }
    }

    /// Runs `f` with the borrow released, then takes it again.
    #[inline(always)]
    pub(super) fn released<R>(&mut self, f: impl FnOnce(&UncheckedAccount) -> R) -> R {
        let account = self.account();
        let access = self.access();
        *self = Self::unheld(&account);
        let result = f(&account);
        match Self::acquire(&account, access) {
            Ok(borrow) => *self = borrow,
            Err(_) => still_borrowed(),
        }
        result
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
