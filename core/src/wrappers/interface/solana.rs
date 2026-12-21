//! `Interface` on the solana runtime, where it wraps an `UncheckedAccount`.

use {
    super::Interface,
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    core::ops::Deref,
};

impl<T: Clone> Interface<T> {
    pub fn try_from(
        info: &UncheckedAccount,
        allowed_ids: &[Address],
        index: usize,
    ) -> Result<Self> {
        if !info.executable {
            return Err(NaclacError::ConstraintExecutable.err(index));
        }

        let mut matched = false;
        for expected_id in allowed_ids {
            if info.key == expected_id {
                matched = true;
                break;
            }
        }

        if !matched {
            return Err(NaclacError::ProgramIdMismatch.err(index));
        }

        Ok(Self {
            info: *info,
            _phantom: core::marker::PhantomData,
        })
    }

    pub fn address(&self) -> Address {
        *self.info.key
    }
}

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Interface<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Interface<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

impl<T: Clone> crate::wrappers::Owner for Interface<T> {
    fn program_owner(&self) -> Address {
        *self.info.owner
    }
}

impl<T: Clone> Deref for Interface<T> {
    type Target = UncheckedAccount;
    fn deref(&self) -> &Self::Target {
        &self.info
    }
}

impl<T: Clone> ToUncheckedAccount for Interface<T> {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

impl<T: Clone> crate::wrappers::ToUncheckedAccounts for Interface<T> {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl<T: Clone> ToAddress for Interface<T> {
    fn address(&self) -> Address {
        *self.info.key
    }
}
