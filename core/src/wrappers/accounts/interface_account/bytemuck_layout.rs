//! `InterfaceAccount<T>` (typed account accepting any of several owners) for the zero-copy bytemuck layout.

use {
    crate::{
        prelude::{Address, NaclacError, Owner, UncheckedAccount},
        wrappers::{accounts::NaclacZeroCopy, ToUncheckedAccount},
    },
    core::{
        marker::PhantomData,
        ops::{Deref, DerefMut},
    },
};

/// Zero-copy `InterfaceAccount<T>`: accepts any owner in `T::OWNERS` instead of
/// `T::validate_account`.
pub struct InterfaceAccount<T: NaclacZeroCopy> {
    pub info: UncheckedAccount,
    header_ptr: *mut T,
    // Private so `Deref` fields on `T` are never shadowed.
    index: usize,
    pub _phantom: PhantomData<T>,
}

unsafe impl<T: NaclacZeroCopy + Send> Send for InterfaceAccount<T> {}
unsafe impl<T: NaclacZeroCopy + Sync> Sync for InterfaceAccount<T> {}

impl<T: NaclacZeroCopy> Clone for InterfaceAccount<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: NaclacZeroCopy> Copy for InterfaceAccount<T> {}

impl<T: NaclacZeroCopy + crate::wrappers::ValidateInterfaceLayout> InterfaceAccount<T> {
    pub fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        super::owner_check::check_interface_owner::<T>(info).map_err(|e| e.err(index))?;
        let header_ptr: *mut T;
        let disc_len = T::DISCRIMINATOR.len();

        #[cfg(not(feature = "pinocchio"))]
        {
            {
                let data = info.try_borrow_data()?;
                if T::load(&data).is_err() {
                    return Err(NaclacError::InvalidAccountDiscriminator.err(index));
                }
                T::check_stored(&data)?;
                T::validate_interface_layout(&data[disc_len..]).map_err(|e| e.err(index))?;
            }
            // SAFETY: the borrow check above passed and its guard is gone, so no reference to the
            // data is live. The pointer comes from the account's own `&mut [u8]` through
            // `addr_of_mut!`, which creates no reference, so writes through it are allowed. It
            // stays valid for the instruction: the runtime does not move account data during one.
            let base = unsafe { core::ptr::addr_of_mut!(**info.data.as_ptr()) } as *mut u8;
            header_ptr = unsafe { base.add(disc_len) } as *mut T;
        }

        #[cfg(feature = "pinocchio")]
        {
            let data = info.data();
            let _: &T =
                T::load(data).map_err(|_| NaclacError::InvalidAccountDiscriminator.err(index))?;
            T::check_stored(data)?;
            T::validate_interface_layout(&data[disc_len..]).map_err(|e| e.err(index))?;
            // SAFETY: as in `Account<T>`'s `try_from`.
            header_ptr = unsafe { info.view.data_ptr().add(disc_len) as *mut T };
        }

        Ok(Self {
            info: *info,
            header_ptr,
            index,
            _phantom: PhantomData,
        })
    }

    /// Same as `try_from` because mutability does not prove the account's type.
    #[inline(always)]
    pub fn try_from_mut(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::try_from(info, index)
    }

    /// Re-checks owner after a CPI that may have closed or reassigned the account.
    pub fn reload(&mut self) -> crate::prelude::Result<()> {
        super::owner_check::check_interface_owner::<T>(&self.info).map_err(|e| e.err(self.index))
    }
}

impl<T: NaclacZeroCopy> Deref for InterfaceAccount<T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        // SAFETY: validated in `try_from`; account data stays unmoved for the instruction.
        unsafe { &*self.header_ptr }
    }
}

impl<T: NaclacZeroCopy> DerefMut for InterfaceAccount<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as in `Deref`.
        unsafe { &mut *self.header_ptr }
    }
}

impl<T: NaclacZeroCopy> ToUncheckedAccount for InterfaceAccount<T> {
    #[inline(always)]
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

#[cfg(not(feature = "pinocchio"))]
impl<T: NaclacZeroCopy> crate::wrappers::ToUncheckedAccounts for InterfaceAccount<T> {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl<T: NaclacZeroCopy> Owner for InterfaceAccount<T> {
    #[inline(always)]
    fn program_owner(&self) -> Address {
        crate::prelude::Owner::program_owner(&self.info)
    }
}

impl<T: NaclacZeroCopy> crate::wrappers::ToAddress for InterfaceAccount<T> {
    #[inline(always)]
    fn address(&self) -> Address {
        self.info.address()
    }
}

impl<T: NaclacZeroCopy> InterfaceAccount<T> {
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

impl<'a, T: NaclacZeroCopy> crate::wrappers::cpi_handle::ToCpiHandle<'a> for InterfaceAccount<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

impl<'a, T: NaclacZeroCopy> crate::wrappers::cpi_handle::ToCpiHandleMut<'a>
    for InterfaceAccount<T>
{
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

impl<T: NaclacZeroCopy> crate::wrappers::AsRefByteSlice for InterfaceAccount<T> {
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

impl<T: NaclacZeroCopy + crate::wrappers::ValidateInterfaceLayout> crate::wrappers::NaclacAccount
    for InterfaceAccount<T>
{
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

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::try_from(info, index)
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::try_from_mut(info, index)
    }
}
