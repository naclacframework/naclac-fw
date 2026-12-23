//! Miri tests for the borrow guards of `src/unchecked_account/pinocchio.rs`.

use {
    crate::unchecked_account::UncheckedAccount,
    pinocchio::account::{AccountView, RuntimeAccount},
};

#[test]
fn a_guard_writes_the_account_data_and_releases_its_borrow() {
    let mut words = [0u64; 16];
    let base = words.as_mut_ptr() as *mut u8;
    // SAFETY: `words` is 128 bytes and 8-aligned, and is laid out here as a `RuntimeAccount`
    // with an unborrowed marker, followed by 3 bytes of data.
    let info = unsafe {
        base.write(0xFF);
        base.add(80).cast::<u64>().write(3);
        UncheckedAccount {
            view: AccountView::new_unchecked(base.cast::<RuntimeAccount>()),
        }
    };
    {
        let mut data = info.try_borrow_mut_data().unwrap();
        data.copy_from_slice(&[1, 2, 3]);
        assert!(info.try_borrow_data().is_err());
    }
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
    assert!(info.try_borrow_mut_data().is_ok());
}
