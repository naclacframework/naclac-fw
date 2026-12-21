//! `Program` on the solana runtime, where it wraps an `UncheckedAccount`.

use {
    super::Program,
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    core::ops::Deref,
};

impl<T: Clone> Program<T> {
    pub fn try_from(
        info: &UncheckedAccount,
        expected_program_id: &Address,
        index: usize,
    ) -> Result<Self> {
        if !info.executable {
            return Err(NaclacError::ConstraintExecutable.err(index));
        }
        if info.key != expected_program_id {
            return Err(NaclacError::ProgramIdMismatch.err(index));
        }
        Ok(Self {
            info: *info,
            _phantom: core::marker::PhantomData,
        })
    }
}

impl<T: Clone> crate::wrappers::Owner for Program<T> {
    fn program_owner(&self) -> Address {
        *self.info.owner
    }
}

impl<T: Clone> Deref for Program<T> {
    type Target = UncheckedAccount;
    fn deref(&self) -> &Self::Target {
        &self.info
    }
}

impl<T: Clone> ToUncheckedAccount for Program<T> {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

impl<T: Clone> crate::wrappers::ToUncheckedAccounts for Program<T> {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl<T: Clone> ToAddress for Program<T> {
    fn address(&self) -> Address {
        *self.info.key
    }
}

impl<T: Clone> Program<T> {
    pub fn address(&self) -> Address {
        *self.info.key
    }
}

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Program<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

impl<'a, T: Clone> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Program<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}
