//! `Interface`: a wrapper that requires its account to be an executable program account whose
//! address is any of an allowed list, such as `TokenInterface` (Token or Token-2022).

#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

use crate::{
    prelude::{Address, Result, UncheckedAccount},
    wrappers::Ids,
};

pub struct Interface<T: Clone = ()> {
    #[cfg(not(feature = "pinocchio"))]
    pub info: UncheckedAccount,
    #[cfg(feature = "pinocchio")]
    pub view: ::pinocchio::AccountView,
    pub _phantom: core::marker::PhantomData<T>,
}

impl<T: Clone> Clone for Interface<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Clone> Copy for Interface<T> {}

#[derive(Clone, Copy)]
pub struct TokenInterface;

impl TokenInterface {
    pub const IDS: &'static [Address] = &[
        crate::prelude::TOKEN_PROGRAM_ID,
        crate::prelude::TOKEN_2022_PROGRAM_ID,
    ];
}

impl Ids for TokenInterface {
    #[inline(always)]
    fn ids() -> &'static [Address] {
        Self::IDS
    }
}

impl<T: Ids + Clone> crate::wrappers::NaclacAccount for Interface<T> {
    const CHECKS_PROGRAM_ID: bool = true;

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, T::ids(), index)
    }
}
