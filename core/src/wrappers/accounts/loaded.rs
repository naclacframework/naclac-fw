//! `Loaded<T>`: a zero-copy account a handler loaded itself, with `try_from`, `try_from_mut` or
//! from a `Remaining` list. It derefs to the wrapper and releases its data borrow when dropped.

#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToUncheckedAccounts;
use {
    crate::{
        prelude::{Address, Result, UncheckedAccount},
        wrappers::{
            AsRefByteSlice, CpiHandle, CpiHandleMut, NaclacAccount, Owner, ToAddress, ToCpiHandle,
            ToCpiHandleMut, ToUncheckedAccount,
        },
    },
    core::ops::{Deref, DerefMut},
};

/// A wrapper that holds its account's data borrow and never releases it by itself.
#[doc(hidden)]
pub trait HoldsBorrow {
    /// # Safety
    ///
    /// The wrapper must not be used afterwards.
    unsafe fn release_borrow(&mut self);
}

pub struct Loaded<T: HoldsBorrow>(T);

impl<T: HoldsBorrow> Loaded<T> {
    #[inline(always)]
    pub(crate) fn new(account: T) -> Self {
        Self(account)
    }
}

impl<T: HoldsBorrow> Drop for Loaded<T> {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: the wrapper is dropped right after this.
        unsafe { self.0.release_borrow() }
    }
}

impl<T: HoldsBorrow> Deref for Loaded<T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: HoldsBorrow> DerefMut for Loaded<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T: HoldsBorrow + NaclacAccount> NaclacAccount for Loaded<T> {
    const IS_SIGNER: bool = T::IS_SIGNER;
    const IS_WRITABLE: bool = T::IS_WRITABLE;
    const PROGRAM_OWNED: bool = T::PROGRAM_OWNED;
    const OWNER_VALIDATED: bool = T::OWNER_VALIDATED;
    const CHECKS_PROGRAM_ID: bool = T::CHECKS_PROGRAM_ID;
    const UNCHECKED: bool = T::UNCHECKED;
    const CARRIES_DATA: bool = T::CARRIES_DATA;

    type Item = Self;

    #[inline(always)]
    fn into_item(self) -> Self {
        self
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        T::try_from(info, index).map(Self)
    }

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> Result<Self> {
        T::try_from_mut(info, index).map(Self)
    }

    #[inline(always)]
    unsafe fn try_from_alias(info: &UncheckedAccount, index: usize) -> Result<Self> {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        unsafe { T::try_from_alias(info, index) }.map(Self)
    }

    #[inline(always)]
    fn held_data(&self) -> Option<&[u8]> {
        self.0.held_data()
    }

    #[inline(always)]
    fn held_value(&self) -> Option<&[u8]> {
        self.0.held_value()
    }

    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        <T as NaclacAccount>::stored_bump(&self.0)
    }

    #[inline(always)]
    fn store_bump(&mut self, bump: u8) {
        <T as NaclacAccount>::store_bump(&mut self.0, bump)
    }

    #[inline(always)]
    fn exit(&self, program_id: &Address) -> Result<()> {
        <T as NaclacAccount>::exit(&self.0, program_id)
    }
}

impl<T: HoldsBorrow + Owner> Owner for Loaded<T> {
    #[inline(always)]
    fn program_owner(&self) -> Address {
        self.0.program_owner()
    }
}

impl<T: HoldsBorrow + ToAddress> ToAddress for Loaded<T> {
    #[inline(always)]
    fn address(&self) -> Address {
        ToAddress::address(&self.0)
    }
}

impl<T: HoldsBorrow + AsRefByteSlice> AsRefByteSlice for Loaded<T> {
    #[inline(always)]
    fn as_ref_byte_slice(&self) -> &[u8] {
        self.0.as_ref_byte_slice()
    }
}

impl<T: HoldsBorrow + ToUncheckedAccount> ToUncheckedAccount for Loaded<T> {
    #[inline(always)]
    fn to_unchecked_account(&self) -> UncheckedAccount {
        self.0.to_unchecked_account()
    }
}

#[cfg(not(feature = "pinocchio"))]
impl<T: HoldsBorrow + ToUncheckedAccounts> ToUncheckedAccounts for Loaded<T> {
    #[inline(always)]
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount> {
        self.0.to_unchecked_accounts()
    }
}

impl<'a, T: HoldsBorrow + ToCpiHandle<'a>> ToCpiHandle<'a> for Loaded<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> CpiHandle<'a> {
        self.0.to_cpi_handle()
    }
}

impl<'a, T: HoldsBorrow + ToCpiHandleMut<'a>> ToCpiHandleMut<'a> for Loaded<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a> {
        self.0.to_cpi_handle_mut()
    }
}
