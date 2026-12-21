//! `CpiHandle` and `CpiHandleMut`: an account passed to a CPI, carrying a shared or an
//! exclusive borrow of it so the compiler enforces the runtime's aliasing rules.

use {
    crate::{prelude::UncheckedAccount, wrappers::ToAddress},
    core::marker::PhantomData,
};

#[repr(transparent)]
pub struct CpiHandle<'a> {
    pub info: UncheckedAccount,
    pub _phantom: PhantomData<&'a ()>,
}

#[repr(transparent)]
pub struct CpiHandleMut<'a> {
    pub info: UncheckedAccount,
    pub _phantom: PhantomData<&'a mut ()>,
}

impl<'a> From<CpiHandleMut<'a>> for CpiHandle<'a> {
    #[inline(always)]
    fn from(handle: CpiHandleMut<'a>) -> Self {
        Self {
            info: handle.info,
            _phantom: PhantomData,
        }
    }
}

impl<'a> Clone for CpiHandle<'a> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a> Copy for CpiHandle<'a> {}

pub trait ToCpiHandle<'a> {
    fn to_cpi_handle(&'a self) -> CpiHandle<'a>;
}

pub trait ToCpiHandleMut<'a> {
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a>;
}

impl<'a> ToCpiHandle<'a> for UncheckedAccount {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> CpiHandle<'a> {
        CpiHandle {
            info: *self,
            _phantom: PhantomData,
        }
    }
}

impl<'a> ToCpiHandleMut<'a> for UncheckedAccount {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a> {
        CpiHandleMut {
            info: *self,
            _phantom: PhantomData,
        }
    }
}

impl<'a> ToAddress for CpiHandle<'a> {
    #[inline(always)]
    fn address(&self) -> crate::prelude::Address {
        self.info.address()
    }
}

impl<'a> ToAddress for CpiHandleMut<'a> {
    #[inline(always)]
    fn address(&self) -> crate::prelude::Address {
        self.info.address()
    }
}

#[cfg(not(feature = "pinocchio"))]
use alloc::boxed::Box;

#[cfg(not(feature = "pinocchio"))]
impl<'a, T: ToCpiHandle<'a>> ToCpiHandle<'a> for Box<T> {
    #[inline(always)]
    fn to_cpi_handle(&'a self) -> CpiHandle<'a> {
        (**self).to_cpi_handle()
    }
}

#[cfg(not(feature = "pinocchio"))]
impl<'a, T: ToCpiHandleMut<'a>> ToCpiHandleMut<'a> for Box<T> {
    #[inline(always)]
    fn to_cpi_handle_mut(&'a mut self) -> CpiHandleMut<'a> {
        (**self).to_cpi_handle_mut()
    }
}
