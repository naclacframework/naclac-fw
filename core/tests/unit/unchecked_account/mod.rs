//! Unit tests for `src/unchecked_account`. `account_with` builds an account for other tests.

use {super::UncheckedAccount, alloc::boxed::Box};

fn account() -> UncheckedAccount {
    account_with(true, false, true, 9)
}

#[cfg(not(feature = "pinocchio"))]
pub(crate) fn account_with(
    signer: bool,
    writable: bool,
    executable: bool,
    owner: u8,
) -> UncheckedAccount {
    use {
        crate::{prelude::Address, unchecked_account::UncheckedAccountData},
        alloc::rc::Rc,
        core::cell::RefCell,
    };

    let data: &'static mut [u8] = Box::leak([1u8, 2, 3].to_vec().into_boxed_slice());
    UncheckedAccount::from_data(Box::leak(Box::new(UncheckedAccountData {
        key: Box::leak(Box::new(Address::new_from_array([5u8; 32]))),
        lamports: Rc::new(RefCell::new(Box::leak(Box::new(42u64)))),
        data: Rc::new(RefCell::new(data)),
        owner: Box::leak(Box::new(Address::new_from_array([owner; 32]))),
        _unused: 0,
        is_signer: signer,
        is_writable: writable,
        executable,
    })))
}

#[cfg(feature = "pinocchio")]
pub(crate) fn account_with(
    signer: bool,
    writable: bool,
    executable: bool,
    owner: u8,
) -> UncheckedAccount {
    use pinocchio::account::{AccountView, RuntimeAccount};

    let words: &'static mut [u64; 16] = Box::leak(Box::new([0u64; 16]));
    // SAFETY: `words` is 128 bytes, 8-aligned, and nothing else uses it.
    let bytes = unsafe { core::slice::from_raw_parts_mut(words.as_mut_ptr() as *mut u8, 128) };
    bytes[..4].copy_from_slice(&[0xFF, signer as u8, writable as u8, executable as u8]);
    bytes[8..40].fill(5);
    bytes[40..72].fill(owner);
    bytes[72..80].copy_from_slice(&42u64.to_le_bytes());
    bytes[80..88].copy_from_slice(&3u64.to_le_bytes());
    bytes[88..91].copy_from_slice(&[1, 2, 3]);
    UncheckedAccount {
        // SAFETY: the buffer above is laid out as a `RuntimeAccount`.
        view: unsafe { AccountView::new_unchecked(words.as_mut_ptr() as *mut RuntimeAccount) },
    }
}

#[test]
fn both_runtimes_answer_the_same_calls_the_same_way() {
    let info = account();
    assert!(info.is_signer());
    assert!(!info.is_writable());
    assert!(info.is_executable());
    assert!(info.lamports() == Ok(42));
    assert!(info.data_len() == Ok(3));
    assert!(info.data_is_empty() == Ok(false));
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
    let address = info.address();
    assert!(AsRef::<[u8]>::as_ref(&address) == [5u8; 32]);
    let owner = info.owner();
    assert!(AsRef::<[u8]>::as_ref(&owner) == [9u8; 32]);
}

#[test]
fn a_mutable_borrow_excludes_every_other_borrow_until_it_is_dropped() {
    let info = account();
    let copy = info;
    let data = info.try_borrow_mut_data().unwrap();
    assert!(copy.try_borrow_data().is_err());
    assert!(copy.try_borrow_mut_data().is_err());
    assert!(copy.data_len() == Ok(3));
    assert!(copy.data_is_empty() == Ok(false));
    drop(data);
    assert!(copy.try_borrow_mut_data().is_ok());
}

#[test]
fn shared_borrows_coexist_and_exclude_a_mutable_borrow() {
    let info = account();
    let first = info.try_borrow_data().unwrap();
    let second = info.try_borrow_data().unwrap();
    assert!(first[..] == second[..]);
    assert!(info.try_borrow_mut_data().is_err());
    drop(first);
    assert!(info.try_borrow_mut_data().is_err());
    drop(second);
    assert!(info.try_borrow_mut_data().is_ok());
}

#[cfg(not(feature = "pinocchio"))]
mod borrowed_account {
    use {
        crate::{
            prelude::Address,
            unchecked_account::{UncheckedAccount, UncheckedAccountData},
        },
        alloc::{boxed::Box, rc::Rc},
        core::cell::RefCell,
    };

    fn account(lamports: u64, data: &[u8]) -> UncheckedAccount {
        let data: &'static mut [u8] = Box::leak(data.to_vec().into_boxed_slice());
        UncheckedAccount::from_data(Box::leak(Box::new(UncheckedAccountData {
            key: Box::leak(Box::new(Address::default())),
            lamports: Rc::new(RefCell::new(Box::leak(Box::new(lamports)))),
            data: Rc::new(RefCell::new(data)),
            owner: Box::leak(Box::new(Address::default())),
            _unused: 0,
            is_signer: false,
            is_writable: true,
            executable: false,
        })))
    }

    #[test]
    fn an_unborrowed_account_reads_succeed() {
        let info = account(7, &[1, 2, 3]);
        assert!(info.lamports() == Ok(7));
        assert!(info.data_len() == Ok(3));
        assert!(info.data_is_empty() == Ok(false));
        assert!(account(0, &[]).data_is_empty() == Ok(true));
    }

    #[test]
    fn a_mutable_borrow_makes_a_lamports_read_fail_instead_of_panicking() {
        let info = account(7, &[1, 2, 3]);
        let _lamports = info.lamports.borrow_mut();
        assert!(info.lamports().is_err());
    }
}
