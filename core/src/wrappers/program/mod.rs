//! `Program`: a wrapper that requires its account to be the executable program account with
//! the expected address, and the marker types naming the well-known programs.

#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

use crate::{
    prelude::{Address, Result, UncheckedAccount},
    wrappers::Id,
};

pub struct Program<T = ()> {
    #[cfg(not(feature = "pinocchio"))]
    pub info: UncheckedAccount,
    #[cfg(feature = "pinocchio")]
    pub view: ::pinocchio::AccountView,
    pub _phantom: core::marker::PhantomData<T>,
}

impl<T> Clone for Program<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Program<T> {}

#[derive(Clone, Copy)]
pub struct System;

#[derive(Clone, Copy)]
pub struct Token;

#[derive(Clone, Copy)]
pub struct Token2022;

#[derive(Clone, Copy)]
pub struct AssociatedToken;

impl Id for System {
    #[inline(always)]
    fn id() -> Address {
        crate::prelude::SYSTEM_PROGRAM_ID
    }
}

impl Id for Token {
    #[inline(always)]
    fn id() -> Address {
        crate::prelude::TOKEN_PROGRAM_ID
    }
}

impl Id for Token2022 {
    #[inline(always)]
    fn id() -> Address {
        crate::prelude::TOKEN_2022_PROGRAM_ID
    }
}

impl Id for AssociatedToken {
    #[inline(always)]
    fn id() -> Address {
        crate::prelude::ASSOCIATED_TOKEN_PROGRAM_ID
    }
}

impl<T: Id + Clone> crate::wrappers::NaclacAccount for Program<T> {
    const CHECKS_PROGRAM_ID: bool = true;

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, &T::id(), index)
    }
}
