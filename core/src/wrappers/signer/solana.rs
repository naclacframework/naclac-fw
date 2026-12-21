//! `Signer` on the solana runtime, where it wraps an `UncheckedAccount`.

use {
    super::Signer,
    crate::{
        prelude::{Address, NaclacError, Result, UncheckedAccount},
        wrappers::{ToAddress, ToUncheckedAccount},
    },
    core::ops::Deref,
};

impl Signer {
    pub fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        if !info.is_signer {
            return Err(NaclacError::ConstraintSigner.err(index));
        }
        Ok(Self { info: *info })
    }
}

impl crate::wrappers::Owner for Signer {
    fn program_owner(&self) -> Address {
        *self.info.owner
    }
}

impl Deref for Signer {
    type Target = UncheckedAccount;
    fn deref(&self) -> &Self::Target {
        &self.info
    }
}

impl ToUncheckedAccount for Signer {
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.info
    }
}

impl crate::wrappers::ToUncheckedAccounts for Signer {
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        crate::prelude::vec![self.info]
    }
}

impl ToAddress for Signer {
    fn address(&self) -> Address {
        *self.info.key
    }
}

impl Signer {
    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        self.info.sub_lamports(amount)
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        self.info.add_lamports(amount)
    }

    pub fn address(&self) -> Address {
        *self.info.key
    }
}

impl<'a> crate::wrappers::cpi_handle::ToCpiHandle<'a> for Signer {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> crate::wrappers::cpi_handle::CpiHandle<'a> {
        crate::wrappers::cpi_handle::ToCpiHandle::to_cpi_handle(&self.info)
    }
}

impl<'a> crate::wrappers::cpi_handle::ToCpiHandleMut<'a> for Signer {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> crate::wrappers::cpi_handle::CpiHandleMut<'a> {
        crate::wrappers::cpi_handle::ToCpiHandleMut::to_cpi_handle_mut(&mut self.info)
    }
}

impl crate::wrappers::AsRefByteSlice for Signer {
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.info.key.as_ref()
    }
}
