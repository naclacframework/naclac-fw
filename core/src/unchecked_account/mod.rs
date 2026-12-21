//! `UncheckedAccount`, the handle to one input account on each runtime, and the helpers over
//! lists of them.

#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

#[cfg(feature = "pinocchio")]
pub use self::pinocchio::{RefMut, UncheckedAccount};
#[cfg(not(feature = "pinocchio"))]
pub use self::solana::{account_handles, UncheckedAccount, UncheckedAccountData};
use crate::{error::NaclacError, prelude::ProgramError};

pub type AccountType = UncheckedAccount;

pub fn next_unchecked_account<'a, I: Iterator<Item = &'a UncheckedAccount>>(
    iter: &mut I,
) -> core::result::Result<&'a UncheckedAccount, ProgramError> {
    iter.next()
        .ok_or(NaclacError::NotEnoughAccountKeys.err(0))
}

#[cfg(test)]
#[path = "../../tests/unit/unchecked_account/mod.rs"]
pub(crate) mod tests;
