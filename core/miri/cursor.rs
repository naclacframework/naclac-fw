//! Miri tests for the account cursors: reading records, through the runtime's list or by walking
//! them with `account-walk`, the original-length write into them, and the repeats behind them.

use {
    crate::{
        addr::Address,
        cursor::{account_header_check, AccountCursor, NON_DUP_MARKER},
        error::NaclacError,
    },
    core::mem::size_of,
    pinocchio::account::{RuntimeAccount, MAX_PERMITTED_DATA_INCREASE},
};

#[cfg(feature = "account-walk")]
use crate::cursor::AccountList;

#[cfg(not(feature = "account-walk"))]
use pinocchio::account::AccountView;

static PROGRAM_ID: Address = Address::new_from_array([7; 32]);

const RECORD_WORDS: usize =
    (size_of::<RuntimeAccount>() + MAX_PERMITTED_DATA_INCREASE + size_of::<u64>()) / 8;

/// Two accounts without data and one repeat of the first.
#[cfg(not(feature = "account-walk"))]
#[test]
fn both_paths_read_a_repeat_behind_the_accounts() {
    let mut records = [0u64; 2 * RECORD_WORDS + 1];
    records[0] = NON_DUP_MARKER as u64;
    records[RECORD_WORDS] = NON_DUP_MARKER as u64;
    let start = records.as_mut_ptr();
    // SAFETY: both offsets are inside `records`.
    let list = [0, RECORD_WORDS, 0]
        .map(|word| unsafe { AccountView::new_unchecked(start.add(word) as *mut RuntimeAccount) });
    let (expected, mask) = account_header_check(false, false, false);
    // SAFETY: the list has three entries over records laid out as the runtime writes them.
    unsafe {
        let mut cursor = AccountCursor::new(list.as_ptr(), &PROGRAM_ID);
        assert!(cursor.try_declared_fast(expected, mask));
        assert!(cursor.try_declared_fast(expected, mask));
        assert!(!cursor.try_declared_fast(expected, mask));
        let result = cursor.finish_walk_slow(&[], 3, &[1, 0, 0, 0], &[0; 4]);
        assert!(result == Err(NaclacError::ConstraintDuplicateMutableAccount.err(0)));

        let mut cursor = AccountCursor::new(list.as_ptr(), &PROGRAM_ID);
        for _ in 0..3 {
            assert!(cursor.try_declared_dup_fast(expected, mask));
        }
    }
}

/// Two accounts without data and one repeat of the first, read by walking them.
#[cfg(feature = "account-walk")]
#[test]
fn walking_reads_a_repeat_behind_the_accounts() {
    let mut records = [0u64; 2 * RECORD_WORDS + 1];
    records[0] = NON_DUP_MARKER as u64;
    records[RECORD_WORDS] = NON_DUP_MARKER as u64;
    // The loader's account count comes before the records.
    let mut input = [3u64; 2 * RECORD_WORDS + 2];
    input[1..].copy_from_slice(&records);
    let (expected, mask) = account_header_check(false, false, false);
    let start = input.as_mut_ptr() as *mut u8;
    let mut list = AccountList::<3>::empty();
    // SAFETY: `input` is the account count and records as the loader writes them.
    unsafe {
        let accounts = list.get(start, 3, core::ptr::null());
        let mut cursor = AccountCursor::new(accounts, &PROGRAM_ID);
        assert!(cursor.try_declared_fast(expected, mask));
        assert!(cursor.try_declared_fast(expected, mask));
        assert!(!cursor.try_declared_fast(expected, mask));
        let result = cursor.finish_walk_slow(&[], 3, &[1, 0, 0, 0], &[0; 4]);
        assert!(result == Err(NaclacError::ConstraintDuplicateMutableAccount.err(0)));

        let accounts = list.get(start, 3, core::ptr::null());
        let mut cursor = AccountCursor::new(accounts, &PROGRAM_ID);
        for _ in 0..3 {
            assert!(cursor.try_declared_dup_fast(expected, mask));
        }
        let views = AccountCursor::views(accounts);
        assert!((*views).account_ptr() == (*views.add(2)).account_ptr());
    }
}
