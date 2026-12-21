//! `UncheckedAccount` on the pinocchio runtime: a `Copy` handle around the loader's `AccountView`.

use {
    crate::prelude::{Address, Result},
    ::pinocchio::AccountView,
};

pub struct RefMut<'a> {
    slice: &'a mut [u8],
}

impl<'a> core::ops::Deref for RefMut<'a> {
    type Target = [u8];
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        self.slice
    }
}

impl<'a> core::ops::DerefMut for RefMut<'a> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.slice
    }
}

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

    pub fn data(&self) -> &[u8] {
        // SAFETY: The AccountView provides a valid data pointer and length from the Solana runtime.
        unsafe { core::slice::from_raw_parts(self.view.data_ptr(), self.view.data_len()) }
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

    pub fn try_borrow_data(&self) -> Result<&[u8]> {
        Ok(self.data())
    }

    pub fn try_borrow_mut_data(&self) -> Result<RefMut<'_>> {
        let view = self.view;
        // SAFETY: the `AccountView` holds a valid data pointer and length from the runtime.
        let slice =
            unsafe { core::slice::from_raw_parts_mut(view.data_ptr() as *mut u8, view.data_len()) };
        Ok(RefMut { slice })
    }

    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        let mut view = self.view;
        let new_lamports = view
            .lamports()
            .checked_sub(amount)
            .ok_or(crate::error::NaclacError::InsufficientFunds.err(0))?;
        view.set_lamports(new_lamports);
        Ok(())
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        let mut view = self.view;
        let new_lamports = view
            .lamports()
            .checked_add(amount)
            .ok_or(crate::error::NaclacError::ArithmeticOverflow.err(0))?;
        view.set_lamports(new_lamports);
        Ok(())
    }

    /// Resizes data; `AccountView` is a `Copy` pointer, so mutating a copy updates the account.
    pub fn resize(&self, new_len: usize) -> Result<()> {
        let mut view = self.view;
        ::pinocchio::Resize::resize(&mut view, new_len)
            .map_err(|_| crate::error::NaclacError::InvalidRealloc.err(0))
    }

    pub fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}
