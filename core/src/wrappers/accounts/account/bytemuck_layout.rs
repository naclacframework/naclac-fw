//! `Account<T>` (owner-checked typed account) for the zero-copy bytemuck layout.

use {
    crate::{
        prelude::{Address, UncheckedAccount},
        wrappers::{
            accounts::{
                data_borrow::{Access, DataBorrow},
                HoldsBorrow, Loaded, NaclacZeroCopy,
            },
            Owner, ToUncheckedAccount,
        },
    },
    core::{
        marker::PhantomData,
        ops::{Deref, DerefMut},
    },
};

/// Zero-copy account; validates discriminator and size once and holds a data pointer. It keeps
/// the account's data borrowed: shared from `try_from`, exclusive from `try_from_mut`.
pub struct Account<T: NaclacZeroCopy> {
    pub info: UncheckedAccount,
    borrow: DataBorrow<T>,
    pub _phantom: PhantomData<T>,
}

// SAFETY: Solana SBF is single-threaded, so the data pointer cannot race across threads.
unsafe impl<T: NaclacZeroCopy + Send> Send for Account<T> {}
unsafe impl<T: NaclacZeroCopy + Sync> Sync for Account<T> {}

impl<T: NaclacZeroCopy> Account<T> {
    /// Validates discriminator and size once; callers must check owner unless
    /// `T::validate_account` does.
    pub fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Loaded<Self>> {
        Self::load(info, Access::SHARED, index).map(Loaded::new)
    }

    /// `try_from` for an account to write to. Fails with `ConstraintMut` if it is read-only.
    pub fn try_from_mut(
        info: &UncheckedAccount,
        index: usize,
    ) -> crate::prelude::Result<Loaded<Self>> {
        crate::wrappers::accounts::require_writable(info, index)?;
        Self::load(info, Access::EXCLUSIVE, index).map(Loaded::new)
    }

    #[inline(always)]
    fn load(info: &UncheckedAccount, access: Access, index: usize) -> crate::prelude::Result<Self> {
        let borrow = DataBorrow::load(info, access, index, T::validate_loaded)?;
        Ok(Self {
            info: *info,
            borrow,
            _phantom: PhantomData,
        })
    }

    /// Runs `f` with this account's data borrow released, then takes it again. For a call that
    /// checks borrows itself, such as another crate's CPI helper. Panics if `f` leaves the data
    /// borrowed.
    #[inline(always)]
    pub fn with_borrow_released<R>(&mut self, f: impl FnOnce(&UncheckedAccount) -> R) -> R {
        self.borrow.released(f)
    }

    /// Stores `value` in place of the `T` and returns the account it now is. This wrapper must
    /// not be used again after an `Ok`.
    #[inline(always)]
    pub(in crate::wrappers::accounts) fn replace_with<U: NaclacZeroCopy>(
        &mut self,
        value: U,
        index: usize,
    ) -> crate::prelude::Result<Account<U>> {
        let borrow = self.borrow.replace(&value, index)?;
        Ok(Account {
            info: borrow.account(),
            borrow,
            _phantom: PhantomData,
        })
    }
}

impl<T: NaclacZeroCopy> HoldsBorrow for Account<T> {
    #[inline(always)]
    unsafe fn release_borrow(&mut self) {
        self.borrow.release()
    }
}

impl<T: NaclacZeroCopy> Deref for Account<T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        // SAFETY: validated in `try_from`; account data stays unmoved for the instruction.
        unsafe { &*self.borrow.header_ptr() }
    }
}

impl<T: NaclacZeroCopy> DerefMut for Account<T> {
    /// Panics if the account was loaded read-only.
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        self.borrow.assert_writable();
        // SAFETY: as in `Deref`, and no shared borrow of the data is held.
        unsafe { &mut *self.borrow.header_ptr() }
    }
}

impl<T: NaclacZeroCopy> ToUncheckedAccount for Account<T> {
    #[inline(always)]
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

#[cfg(not(feature = "pinocchio"))]
impl<T: NaclacZeroCopy> crate::wrappers::ToUncheckedAccounts for Account<T> {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl<T: NaclacZeroCopy> Owner for Account<T> {
    #[inline(always)]
    fn program_owner(&self) -> Address {
        crate::prelude::Owner::program_owner(&self.info)
    }
}

impl<T: NaclacZeroCopy> crate::wrappers::ToAddress for Account<T> {
    #[inline(always)]
    fn address(&self) -> Address {
        self.info.address()
    }
}

impl<T: NaclacZeroCopy> Account<T> {
    pub fn sub_lamports(&self, amount: u64) -> crate::prelude::Result<()> {
        self.info.sub_lamports(amount)
    }

    pub fn add_lamports(&self, amount: u64) -> crate::prelude::Result<()> {
        self.info.add_lamports(amount)
    }

    pub fn address(&self) -> Address {
        self.info.address()
    }
}

impl<'a, T: NaclacZeroCopy> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Account<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

impl<'a, T: NaclacZeroCopy> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Account<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        self.borrow.cpi_handle_mut(self.info)
    }
}

impl<T: NaclacZeroCopy> crate::wrappers::AsRefByteSlice for Account<T> {
    fn as_ref_byte_slice(&self) -> &[u8] {
        #[cfg(feature = "pinocchio")]
        {
            self.info.view.address().as_ref()
        }
        #[cfg(not(feature = "pinocchio"))]
        {
            self.info.key.as_ref()
        }
    }
}

impl<T: NaclacZeroCopy> crate::wrappers::NaclacAccount for Account<T> {
    const PROGRAM_OWNED: bool = <T as crate::wrappers::Discriminator>::PROGRAM_OWNED;
    const OWNER_VALIDATED: bool = true;
    const CARRIES_DATA: bool = true;

    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        <T as crate::wrappers::Discriminator>::stored_bump(self)
    }

    #[inline(always)]
    fn store_bump(&mut self, bump: u8) {
        <T as crate::wrappers::Discriminator>::store_bump(self, bump)
    }

    type Item = Loaded<Self>;

    #[inline(always)]
    fn into_item(self) -> Loaded<Self> {
        Loaded::new(self)
    }

    #[inline(always)]
    unsafe fn discard(&mut self) {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        unsafe { self.release_borrow() }
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::load(info, Access::SHARED, index)
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::load(info, Access::EXCLUSIVE, index)
    }

    #[inline(always)]
    unsafe fn try_from_alias(
        info: &UncheckedAccount,
        index: usize,
    ) -> crate::prelude::Result<Self> {
        Self::load(info, Access::ALIASED, index)
    }

    #[inline(always)]
    fn held_data(&self) -> Option<&[u8]> {
        self.borrow.data()
    }
}
