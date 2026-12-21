//! `Program` on the pinocchio runtime, where it wraps an `AccountView`.

use {
    super::Program,
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    ::pinocchio::AccountView,
    core::ops::Deref,
};

impl<T> Clone for Program<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Program<T> {}

impl<T: Clone> Program<T> {
    pub fn try_from(
        info: &UncheckedAccount,
        expected_program_id: &Address,
        index: usize,
    ) -> Result<Self> {
        if !info.view.executable() {
            return Err(NaclacError::ConstraintExecutable.err(index));
        }
        if info.view.address() != expected_program_id.as_address() {
            return Err(NaclacError::ProgramIdMismatch.err(index));
        }
        Ok(Self {
            view: info.view,
            _phantom: core::marker::PhantomData,
        })
    }

    pub fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Program<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::CpiHandle {
            info: UncheckedAccount { view: self.view },
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Program<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::CpiHandleMut {
            info: UncheckedAccount { view: self.view },
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<T: Clone> crate::wrappers::Owner for Program<T> {
    fn program_owner(&self) -> Address {
        Address::from_address(self.view.owner())
    }
}

impl<T: Clone> Deref for Program<T> {
    type Target = AccountView;
    fn deref(&self) -> &Self::Target {
        &self.view
    }
}

impl<T: Clone> crate::wrappers::ToRuntimeView for Program<T> {
    fn to_runtime_view(&self) -> AccountView {
        self.view
    }
}

impl<T: Clone> ToUncheckedAccount for Program<T> {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        UncheckedAccount { view: self.view }
    }
}

impl<T: Clone> ToAddress for Program<T> {
    fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}
