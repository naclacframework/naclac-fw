//! The wrapper traits for `UncheckedAccount` on each runtime.

#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

use {super::NaclacAccount, crate::prelude::UncheckedAccount};

impl NaclacAccount for UncheckedAccount {
    const UNCHECKED: bool = true;

    type Item = Self;

    #[inline(always)]
    fn into_item(self) -> Self {
        self
    }

    #[inline(always)]
    fn try_from(info: &UncheckedAccount, _index: usize) -> crate::prelude::Result<Self> {
        Ok(*info)
    }
}
