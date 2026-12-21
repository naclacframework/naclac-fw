//! Unit tests for `src/system_program/pinocchio.rs`.

use {
    super::transfer,
    crate::prelude::{CpiHandleMut, ProgramError, UncheckedAccount},
    core::marker::PhantomData,
    pinocchio::account::{AccountView, RuntimeAccount, NOT_BORROWED},
};

fn runtime_account(borrow_state: u8) -> RuntimeAccount {
    // SAFETY: `RuntimeAccount` is plain data, and all-zero bytes are a valid value.
    let mut account: RuntimeAccount = unsafe { core::mem::zeroed() };
    account.borrow_state = borrow_state;
    account
}

fn handle(account: &mut RuntimeAccount) -> CpiHandleMut<'_> {
    CpiHandleMut {
        // SAFETY: `account` is a live `RuntimeAccount` that the handle borrows exclusively.
        info: UncheckedAccount {
            view: unsafe { AccountView::new_unchecked(account) },
        },
        _phantom: PhantomData,
    }
}

#[test]
fn a_transfer_from_a_borrowed_account_is_rejected_before_it_is_sent() {
    for state in [0, 2, NOT_BORROWED - 1] {
        let mut from = runtime_account(state);
        let mut to = runtime_account(NOT_BORROWED);
        let result = transfer(handle(&mut from), handle(&mut to), 1);
        assert!(result == Err(ProgramError::AccountBorrowFailed));
    }
}

#[test]
fn a_transfer_to_a_borrowed_account_is_rejected_before_it_is_sent() {
    for state in [0, 2, NOT_BORROWED - 1] {
        let mut from = runtime_account(NOT_BORROWED);
        let mut to = runtime_account(state);
        let result = transfer(handle(&mut from), handle(&mut to), 1);
        assert!(result == Err(ProgramError::AccountBorrowFailed));
    }
}
