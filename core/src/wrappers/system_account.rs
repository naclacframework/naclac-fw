//! `SystemAccount`: a wrapper that requires its account to be owned by the System Program, such as
//! a wallet or a PDA that only holds lamports.

use {
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount, SYSTEM_PROGRAM_ID},
        wrappers::{
            AsRefByteSlice, CpiHandle, CpiHandleMut, NaclacAccount, Owner, ToAddress, ToCpiHandle,
            ToCpiHandleMut, ToUncheckedAccount,
        },
    },
    core::ops::Deref,
};

pub struct SystemAccount {
    pub info: UncheckedAccount,
}

impl SystemAccount {
    /// Fails with `ConstraintOwner` unless the System Program owns `info`.
    #[inline(always)]
    pub fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        if info.program_owner() != SYSTEM_PROGRAM_ID {
            return Err(NaclacError::ConstraintOwner.err(index));
        }
        Ok(Self { info: *info })
    }
}

/// `OWNER_VALIDATED` stays false: it means an owner that proves the address is a PDA, and the
/// System Program also owns ordinary wallets.
impl NaclacAccount for SystemAccount {
    type Item = Self;

    #[inline(always)]
    fn into_item(self) -> Self {
        self
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }
}

impl Deref for SystemAccount {
    type Target = UncheckedAccount;

    #[inline(always)]
    fn deref(&self) -> &UncheckedAccount {
        &self.info
    }
}

#[cfg(feature = "pinocchio")]
impl crate::wrappers::ToRuntimeView for SystemAccount {
    fn to_runtime_view(&self) -> ::pinocchio::AccountView {
        self.info.view
    }
}

impl ToUncheckedAccount for SystemAccount {
    #[inline(always)]
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

#[cfg(not(feature = "pinocchio"))]
impl crate::wrappers::ToUncheckedAccounts for SystemAccount {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl Owner for SystemAccount {
    #[inline(always)]
    fn program_owner(&self) -> Address {
        self.info.program_owner()
    }
}

impl ToAddress for SystemAccount {
    #[inline(always)]
    fn address(&self) -> Address {
        self.info.address()
    }
}

impl<'a> ToCpiHandle<'a> for SystemAccount {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> CpiHandle<'a> {
        self.info.to_cpi_handle()
    }
}

impl<'a> ToCpiHandleMut<'a> for SystemAccount {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a> {
        self.info.to_cpi_handle_mut()
    }
}

impl AsRefByteSlice for SystemAccount {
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

#[cfg(test)]
#[path = "../../tests/unit/wrappers/system_account.rs"]
mod tests;
