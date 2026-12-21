//! `Signer`: a wrapper that requires its account to have signed the transaction.

#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

use crate::prelude::{Result, UncheckedAccount};

#[derive(Clone)]
#[cfg_attr(feature = "pinocchio", derive(Copy))]
pub struct Signer {
    #[cfg(not(feature = "pinocchio"))]
    pub info: UncheckedAccount,
    #[cfg(feature = "pinocchio")]
    pub view: ::pinocchio::AccountView,
}

impl crate::wrappers::NaclacAccount for Signer {
    const IS_SIGNER: bool = true;

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, index: usize) -> Result<Self> {
        Self::try_from(info, index)
    }
}
