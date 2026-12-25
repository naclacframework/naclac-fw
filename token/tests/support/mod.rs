//! Host-side accounts and raw account bytes for the unit tests and Miri, the same on both
//! runtimes. No CPI leaves a host test, so an account only has to read like a loaded one.

use alloc::vec;
use {
    crate::prelude::{Address, UncheckedAccount},
    alloc::{boxed::Box, vec::Vec},
};

/// An address whose 32 bytes are all `seed`.
pub(crate) fn key(seed: u8) -> Address {
    Address::new_from_array([seed; 32])
}

/// A writable, signing account at `address`, owned by `owner` and holding `data`.
pub(crate) fn account(address: Address, owner: Address, data: &[u8]) -> UncheckedAccount {
    build(address, owner, data, false)
}

/// The executable account of the program at `address`.
pub(crate) fn program(address: Address) -> UncheckedAccount {
    build(address, key(0), &[], true)
}

#[cfg(not(feature = "pinocchio"))]
fn build(address: Address, owner: Address, data: &[u8], executable: bool) -> UncheckedAccount {
    use {crate::prelude::UncheckedAccountData, alloc::rc::Rc, core::cell::RefCell};

    let data: &'static mut [u8] = Box::leak(data.to_vec().into_boxed_slice());
    UncheckedAccount::from_data(Box::leak(Box::new(UncheckedAccountData {
        key: Box::leak(Box::new(address)),
        lamports: Rc::new(RefCell::new(Box::leak(Box::new(1u64)))),
        data: Rc::new(RefCell::new(data)),
        owner: Box::leak(Box::new(owner)),
        _unused: 0,
        is_signer: true,
        is_writable: true,
        executable,
    })))
}

#[cfg(feature = "pinocchio")]
fn build(address: Address, owner: Address, data: &[u8], executable: bool) -> UncheckedAccount {
    use ::pinocchio::account::{AccountView, RuntimeAccount};

    const HEADER: usize = 88;
    let words: &'static mut [u64] =
        Box::leak(vec![0u64; (HEADER + data.len()).div_ceil(8)].into_boxed_slice());
    let start = words.as_mut_ptr();
    // SAFETY: the words cover the header and the data and nothing else uses them.
    let bytes = unsafe { core::slice::from_raw_parts_mut(start.cast::<u8>(), words.len() * 8) };
    bytes[..4].copy_from_slice(&[0xFF, 1, 1, executable as u8]);
    bytes[8..40].copy_from_slice(&address.to_bytes());
    bytes[40..72].copy_from_slice(&owner.to_bytes());
    bytes[72..80].copy_from_slice(&1u64.to_le_bytes());
    bytes[80..HEADER].copy_from_slice(&(data.len() as u64).to_le_bytes());
    bytes[HEADER..HEADER + data.len()].copy_from_slice(data);
    UncheckedAccount {
        // SAFETY: the 8-aligned buffer above is laid out as a `RuntimeAccount` and its data.
        view: unsafe { AccountView::new_unchecked(start.cast::<RuntimeAccount>()) },
    }
}

/// An initialized token account of `mint` held by `owner`, with no optional field set.
pub(crate) fn token_account_data(mint: Address, owner: Address, amount: u64) -> Vec<u8> {
    let mut data = vec![0u8; 165];
    data[..32].copy_from_slice(&mint.to_bytes());
    data[32..64].copy_from_slice(&owner.to_bytes());
    data[64..72].copy_from_slice(&amount.to_le_bytes());
    data[108] = 1;
    data
}

/// An initialized mint with a mint authority and no freeze authority.
pub(crate) fn mint_data(mint_authority: Address, decimals: u8) -> Vec<u8> {
    let mut data = vec![0u8; 82];
    data[0] = 1;
    data[4..36].copy_from_slice(&mint_authority.to_bytes());
    data[44] = decimals;
    data[45] = 1;
    data
}

/// `base` zero-padded to 165 bytes, then the account type byte and the TLV `entries`.
pub(crate) fn with_extensions(
    mut base: Vec<u8>,
    account_type: u8,
    entries: &[(u16, &[u8])],
) -> Vec<u8> {
    base.resize(165, 0);
    base.push(account_type);
    for &(entry_type, value) in entries {
        base.extend_from_slice(&entry_type.to_le_bytes());
        base.extend_from_slice(&(value.len() as u16).to_le_bytes());
        base.extend_from_slice(value);
    }
    base
}
