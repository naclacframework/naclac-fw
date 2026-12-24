//! The wrapper traits for `Box<T>`, so a boxed account is used as the account it holds.

#[cfg(not(feature = "pinocchio"))]
use super::ToUncheckedAccounts;
use {
    super::{AsRefByteSlice, NaclacAccount, Owner, ToAddress, ToUncheckedAccount},
    crate::prelude::{Address, UncheckedAccount},
    alloc::boxed::Box,
};

impl<T: NaclacAccount> NaclacAccount for Box<T> {
    const IS_SIGNER: bool = T::IS_SIGNER;
    const IS_WRITABLE: bool = T::IS_WRITABLE;
    const PROGRAM_OWNED: bool = T::PROGRAM_OWNED;
    const OWNER_VALIDATED: bool = T::OWNER_VALIDATED;
    const CHECKS_PROGRAM_ID: bool = T::CHECKS_PROGRAM_ID;
    const UNCHECKED: bool = T::UNCHECKED;
    const CARRIES_DATA: bool = T::CARRIES_DATA;

    type Item = Box<T::Item>;

    #[inline(always)]
    fn into_item(self) -> Box<T::Item> {
        Box::new((*self).into_item())
    }

    #[inline(always)]
    unsafe fn discard(&mut self) {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        unsafe { (**self).discard() }
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Ok(Box::new(T::try_from(info, index)?))
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Ok(Box::new(T::try_from_mut(info, index)?))
    }

    #[inline(always)]
    unsafe fn try_from_alias(
        info: &UncheckedAccount,
        index: usize,
    ) -> crate::prelude::Result<Self> {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        Ok(Box::new(unsafe { T::try_from_alias(info, index) }?))
    }

    #[inline(always)]
    fn held_data(&self) -> Option<&[u8]> {
        (**self).held_data()
    }

    #[inline(always)]
    fn held_value(&self) -> Option<&[u8]> {
        (**self).held_value()
    }

    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        <T as NaclacAccount>::stored_bump(self)
    }

    #[inline(always)]
    fn store_bump(&mut self, bump: u8) {
        <T as NaclacAccount>::store_bump(self, bump)
    }

    #[inline(always)]
    fn exit(&self, program_id: &crate::prelude::Address) -> crate::prelude::Result<()> {
        (**self).exit(program_id)
    }
}

impl<T: Owner> Owner for Box<T> {
    #[inline(always)]
    fn program_owner(&self) -> Address {
        (**self).program_owner()
    }
}

impl<T: ToAddress> ToAddress for Box<T> {
    #[inline(always)]
    fn address(&self) -> Address {
        (**self).address()
    }
}

impl<T: AsRefByteSlice> AsRefByteSlice for Box<T> {
    #[inline(always)]
    fn as_ref_byte_slice(&self) -> &[u8] {
        (**self).as_ref_byte_slice()
    }
}

impl<T: ToUncheckedAccount> ToUncheckedAccount for Box<T> {
    #[inline(always)]
    fn to_unchecked_account(&self) -> UncheckedAccount {
        (**self).to_unchecked_account()
    }
}

#[cfg(not(feature = "pinocchio"))]
impl<T: ToUncheckedAccounts> ToUncheckedAccounts for Box<T> {
    #[inline(always)]
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        (**self).to_unchecked_accounts()
    }
}
