//! The traits the account wrappers implement and the derive and the handlers call.

use crate::prelude::{Address, UncheckedAccount};
#[cfg(feature = "pinocchio")]
use ::pinocchio::AccountView;

pub trait ToAddress {
    fn address(&self) -> Address;
}

#[cfg(feature = "pinocchio")]
pub trait ToRuntimeView {
    fn to_runtime_view(&self) -> AccountView;
}

pub trait Owner {
    fn program_owner(&self) -> Address;
}

/// Leading discriminator bytes (empty for foreign types). No default so implementors cannot
/// silently inherit an all-zero discriminator.
pub trait Discriminator {
    const DISCRIMINATOR: &'static [u8];

    /// False for foreign types that check their own owner in `validate_account`; a discriminator
    /// alone does not prove ownership.
    const PROGRAM_OWNED: bool = true;

    /// True for a type whose load checks are long and which one instruction often loads several
    /// times: a program then has one copy of them, called, instead of one per field.
    #[doc(hidden)]
    const SHARE_LOAD_CHECKS: bool = false;

    /// Extra construction-time validation (such as owner checks) beyond discriminator and size.
    #[inline(always)]
    fn validate_account(_info: &UncheckedAccount, _index: usize) -> crate::prelude::Result<()> {
        Ok(())
    }

    /// `validate_account` for a loader that already read `data`, the account's whole data.
    #[doc(hidden)]
    #[inline(always)]
    fn validate_loaded(
        info: &UncheckedAccount,
        _data: &[u8],
        index: usize,
    ) -> crate::prelude::Result<()> {
        Self::validate_account(info, index)
    }

    /// Checked before Borsh/Wincode write-back so fields cannot outgrow their `#[max_len]`.
    #[inline(always)]
    fn within_max_len(&self) -> bool {
        true
    }

    /// PDA bump stored in account data, if any (`#[account]` overrides when a `bump` field exists).
    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        None
    }

    /// Writes `bump` into account data if the type stores one.
    #[inline(always)]
    fn store_bump(&mut self, _bump: u8) {}
}

/// Allowed owners and post-discriminator byte validation for `InterfaceAccount<T>`, because
/// `InterfaceAccount<T>::try_from` skips `T::validate_account`'s single-owner check.
pub trait ValidateInterfaceLayout {
    const OWNERS: &'static [Address];

    #[inline(always)]
    fn validate_interface_layout(
        _data: &[u8],
    ) -> core::result::Result<(), crate::prelude::NaclacError> {
        Ok(())
    }
}

/// Bytes of a value used as a PDA seed.
pub trait AsRefByteSlice {
    fn as_ref_byte_slice(&self) -> &[u8];
}

pub trait ToUncheckedAccount {
    fn to_unchecked_account(&self) -> UncheckedAccount;
}

pub trait ToUncheckedAccounts {
    #[cfg(not(feature = "pinocchio"))]
    fn to_unchecked_accounts(&self) -> crate::prelude::Vec<UncheckedAccount>;
}

/// Account wrapper contract used by `#[derive(Accounts)]` for loading, checks, and teardown.
pub trait NaclacAccount: Sized {
    /// True when `try_from` enforces signer, suppressing the derive's own signer check.
    const IS_SIGNER: bool = false;

    const IS_WRITABLE: bool = false;

    /// True when `try_from` skips the owner check so callers must check program ownership.
    const PROGRAM_OWNED: bool = false;

    /// True when ownership is proven via `PROGRAM_OWNED` or `validate_account`; required to skip
    /// off-curve checks during bump discovery.
    const OWNER_VALIDATED: bool = false;

    /// True when `try_from` validates program id(s), suppressing the derive's `address` check.
    const CHECKS_PROGRAM_ID: bool = false;

    /// True when the wrapper performs no validation and requires a `/// SAFETY:` field doc.
    const UNCHECKED: bool = false;

    /// True when the wrapper holds deserialized data affecting `load_and_validate` stack size.
    const CARRIES_DATA: bool = false;

    /// True for `Migration`, whose resize and teardown checks the derive writes only for a field
    /// that names it directly.
    #[doc(hidden)]
    const MIGRATES: bool = false;

    /// What a handler gets for an account it loads itself: `Self`, or `Loaded<Self>` for a
    /// wrapper that holds a data borrow.
    type Item;

    fn into_item(self) -> Self::Item;

    /// Releases the data borrow of a wrapper that holds one.
    ///
    /// # Safety
    ///
    /// The wrapper must not be used afterwards.
    #[doc(hidden)]
    #[inline(always)]
    unsafe fn discard(&mut self) {}

    /// Builds and validates from `info` at `index`. Callers must enforce `PROGRAM_OWNED`.
    fn try_from(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self>;

    #[inline(always)]
    fn try_from_mut(info: &UncheckedAccount, index: usize) -> crate::prelude::Result<Self> {
        Self::try_from(info, index)
    }

    /// Loads an `unsafe(alias)` field. A wrapper that would hold its account's data borrow holds
    /// none here, so another field can load the same account.
    ///
    /// # Safety
    ///
    /// The caller must not use a reference into this account's data while another field that
    /// aliases it writes to the data.
    #[inline(always)]
    unsafe fn try_from_alias(
        info: &UncheckedAccount,
        index: usize,
    ) -> crate::prelude::Result<Self> {
        Self::try_from_mut(info, index)
    }

    /// The account's data when this wrapper holds its borrow, which makes `try_borrow_data` on
    /// the account fail if the wrapper was loaded `mut`. `None` means to borrow it.
    #[inline(always)]
    fn held_data(&self) -> Option<&[u8]> {
        None
    }

    /// Saves the account. Fails with `AccountNotSaved` for a `PROGRAM_OWNED` account that a CPI
    /// gave to another program while it had unsaved changes, so the caller must have checked that
    /// this program owned it.
    #[inline(always)]
    fn exit(&self, _program_id: &crate::prelude::Address) -> crate::prelude::Result<()> {
        Ok(())
    }

    /// Forwards to `Discriminator::stored_bump` for `#[account]` wrappers.
    #[inline(always)]
    fn stored_bump(&self) -> Option<u8> {
        None
    }

    /// Forwards to `Discriminator::store_bump` for `#[account]` wrappers.
    #[inline(always)]
    fn store_bump(&mut self, _bump: u8) {}
}

pub trait Id {
    fn id() -> Address;
}

pub trait Ids {
    fn ids() -> &'static [Address];
}
