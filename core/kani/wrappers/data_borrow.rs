//! Kani proofs for `src/wrappers/accounts/data_borrow/pinocchio.rs`: the borrow count a zero-copy
//! wrapper takes and gives back, from every state an account can be in.

use super::*;

/// An account whose data is borrowed in any way.
fn any_borrowed() -> RuntimeAccount {
    RuntimeAccount {
        borrow_state: kani::any(),
        ..Default::default()
    }
}

fn info_of(account: &mut RuntimeAccount) -> UncheckedAccount {
    UncheckedAccount {
        // SAFETY: the account outlives every use of the handle in these proofs.
        view: unsafe { AccountView::new_unchecked(account) },
    }
}

/// An exclusive borrow is taken only from unborrowed data, and while it is held no other access is
/// free. Releasing it leaves the data unborrowed.
#[kani::proof]
fn prove_an_exclusive_borrow_excludes_every_other() {
    let mut account = any_borrowed();
    let before = account.borrow_state;
    let info = info_of(&mut account);
    assert!(is_free(&info, Access::EXCLUSIVE) == (before == NOT_BORROWED));
    if !is_free(&info, Access::EXCLUSIVE) {
        return;
    }
    // SAFETY: `is_free` just accepted this access.
    unsafe { take(&info, Access::EXCLUSIVE) };
    assert!(!is_free(&info, Access::EXCLUSIVE));
    assert!(!is_free(&info, Access::SHARED));
    assert!(!is_free(&info, Access::ALIASED));
    // SAFETY: taken above, and not released since.
    unsafe { release(&info, Access::EXCLUSIVE) };
    assert!(info.view.account_ptr() == &account as *const RuntimeAccount);
    assert!(account.borrow_state == before);
}

/// A shared borrow is never taken from exclusively borrowed data, and while it is held no
/// exclusive one is free. Releasing it restores the count.
#[kani::proof]
fn prove_a_shared_borrow_excludes_an_exclusive_one() {
    let mut account = any_borrowed();
    let before = account.borrow_state;
    let info = info_of(&mut account);
    if !is_free(&info, Access::SHARED) {
        assert!(before < 2);
        return;
    }
    assert!(before != 0);
    // SAFETY: `is_free` just accepted this access.
    unsafe { take(&info, Access::SHARED) };
    assert!(!is_free(&info, Access::EXCLUSIVE));
    assert!(!info.view.is_borrowed_mut());
    // SAFETY: taken above, and not released since.
    unsafe { release(&info, Access::SHARED) };
    assert!(account.borrow_state == before);
}

/// An aliased wrapper leaves the count as it was.
#[kani::proof]
fn prove_an_aliased_wrapper_takes_no_borrow() {
    let mut account = any_borrowed();
    let before = account.borrow_state;
    let info = info_of(&mut account);
    kani::assume(is_free(&info, Access::ALIASED));
    // SAFETY: `is_free` accepted this access, and it is released once.
    unsafe {
        take(&info, Access::ALIASED);
        release(&info, Access::ALIASED);
    }
    assert!(account.borrow_state == before);
}

/// The guard finds its own account again from the start of the account's data.
#[kani::proof]
fn prove_the_guard_finds_its_account_from_the_data() {
    let mut account = any_borrowed();
    let start: *const RuntimeAccount = &account;
    let info = info_of(&mut account);
    let data_start = info.data_raw() as *mut u8;
    // SAFETY: `data_start` is where the data of `info` starts.
    let found = unsafe { Source::of(&info).account(data_start) };
    assert!(found.view.account_ptr() == start);
}
