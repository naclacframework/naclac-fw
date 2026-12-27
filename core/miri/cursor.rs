//! Miri tests for `src/cursor/account_cursor.rs`: reading records through the runtime's list, the
//! original-length write into them, and the step from a full record to the repeats behind it.

use {
    crate::{
        addr::Address,
        cursor::{account_header_check, AccountCursor, NON_DUP_MARKER},
        error::NaclacError,
    },
    core::mem::size_of,
    pinocchio::account::{AccountView, RuntimeAccount, MAX_PERMITTED_DATA_INCREASE},
};

static PROGRAM_ID: Address = Address::new_from_array([7; 32]);

const RECORD_WORDS: usize =
    (size_of::<RuntimeAccount>() + MAX_PERMITTED_DATA_INCREASE + size_of::<u64>()) / 8;

/// Two accounts without data and one repeat of the first.
#[test]
fn both_paths_read_a_repeat_behind_the_accounts() {
    let mut records = [0u64; 2 * RECORD_WORDS + 1];
    records[0] = NON_DUP_MARKER as u64;
    records[RECORD_WORDS] = NON_DUP_MARKER as u64;
    let start = records.as_mut_ptr();
    // SAFETY: both offsets are inside `records`.
    let list = [0, RECORD_WORDS, 0].map(|word| unsafe {
        AccountView::new_unchecked(start.add(word) as *mut RuntimeAccount)
    });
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
