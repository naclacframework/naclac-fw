//! `Interface` on the pinocchio runtime, where it wraps an `AccountView`.

use {
    super::Interface,
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    ::pinocchio::AccountView,
    core::ops::Deref,
};

impl<T: Clone> Interface<T> {
    pub fn try_from(
        info: &UncheckedAccount,
        allowed_ids: &[Address],
        index: usize,
    ) -> Result<Self> {
        if !info.view.executable() {
            return Err(NaclacError::ConstraintExecutable.err(index));
        }
        let mut matched = false;
        for expected_id in allowed_ids {
            if info.view.address() == expected_id.as_address() {
                matched = true;
                break;
            }
        }

        if !matched {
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

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Interface<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::CpiHandle {
            info: UncheckedAccount { view: self.view },
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Interface<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::CpiHandleMut {
            info: UncheckedAccount { view: self.view },
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<T: Clone> crate::wrappers::Owner for Interface<T> {
    fn program_owner(&self) -> Address {
        Address::from_address(self.view.owner())
    }
}

impl<T: Clone> Deref for Interface<T> {
    type Target = AccountView;
    fn deref(&self) -> &Self::Target {
        &self.view
    }
}

impl<T: Clone> crate::wrappers::ToRuntimeView for Interface<T> {
    fn to_runtime_view(&self) -> AccountView {
        self.view
    }
}

impl<T: Clone> ToUncheckedAccount for Interface<T> {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        UncheckedAccount { view: self.view }
    }
}

impl<T: Clone> ToAddress for Interface<T> {
    fn address(&self) -> Address {
        Address::from_address(self.view.address())
    }
}
