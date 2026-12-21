//! `Signer` on the pinocchio runtime, where it wraps an `AccountView`.

use {
    super::Signer,
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    ::pinocchio::AccountView,
    core::ops::Deref,
};

impl Signer {
    pub fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        if !info.is_signer() {
            return Err(NaclacError::ConstraintSigner.err(index));
        }
        Ok(Self { view: info.view })
    }

    /// Wraps `info` without re-checking `is_signer`, for loaders after the walk checked it.
    ///
    /// # Safety
    ///
    /// `info` must be a signer of the current instruction.
    #[doc(hidden)]
    #[inline(always)]
    pub unsafe fn from_verified_signer(info: &UncheckedAccount) -> Self {
        Self { view: info.view }
    }
}

impl Deref for Signer {
    type Target = AccountView;
    fn deref(&self) -> &Self::Target {
        &self.view
    }
}

impl crate::wrappers::ToRuntimeView for Signer {
    fn to_runtime_view(&self) -> AccountView {
        self.view
    }
}

impl ToUncheckedAccount for Signer {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        UncheckedAccount { view: self.view }
    }
}

impl crate::wrappers::Owner for Signer {
    fn program_owner(&self) -> Address {
        Address::from_address(self.view.owner())
    }
}

impl ToAddress for Signer {
    fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}

impl Signer {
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

    pub fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}

impl<'a> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Signer {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::CpiHandle {
            info: UncheckedAccount { view: self.view },
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<'a> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Signer {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::CpiHandleMut {
            info: UncheckedAccount { view: self.view },
            _phantom: core::marker::PhantomData,
        }
    }
}

impl crate::wrappers::AsRefByteSlice for Signer {
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.view.address().as_ref()
    }
}
