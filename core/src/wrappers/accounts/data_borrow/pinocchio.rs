//! Taking and releasing a data borrow on the pinocchio runtime, where it is a count in the
//! account's own `borrow_state` byte.

use {
    super::Access,
    crate::prelude::UncheckedAccount,
    ::pinocchio::account::{AccountView, RuntimeAccount, NOT_BORROWED},
};

#[inline(always)]
pub(super) fn is_free(info: &UncheckedAccount, access: Access) -> bool {
    if access == Access::EXCLUSIVE {
        info.view.check_borrow_mut().is_ok()
    } else {
        info.view.check_borrow().is_ok()
    }
}

/// # Safety
///
/// `is_free` must have accepted `access`, with no borrow taken since.
#[inline(always)]
pub(super) unsafe fn take(info: &UncheckedAccount, access: Access) {
    let mut view = info.view;
    let account = view.account_mut_ptr();
    // SAFETY: the view points at a live account, and the state becomes what a guard of this
    // access would set.
    unsafe {
        match access {
            Access::SHARED => {
                (*account).borrow_state = (*account).borrow_state.wrapping_sub(1);
            }
            Access::EXCLUSIVE => (*account).borrow_state = 0,
            _ => {}
        }
    }
}

/// # Safety
///
/// `take` must have been called with this `access`, and not released since.
#[inline(always)]
pub(super) unsafe fn release(info: &UncheckedAccount, access: Access) {
    let mut view = info.view;
    let account = view.account_mut_ptr();
    // SAFETY: the view points at a live account, and the state goes back to what it was before
    // `take`.
    unsafe {
        match access {
            Access::SHARED => {
                (*account).borrow_state = (*account).borrow_state.wrapping_add(1);
            }
            Access::EXCLUSIVE => (*account).borrow_state = NOT_BORROWED,
            _ => {}
        }
    }
}

/// Finds the held account again. The runtime places each account right before its data, so the
/// data pointer is enough.
pub(super) struct Source;

impl Source {
    #[inline(always)]
    pub(super) fn of(_info: &UncheckedAccount) -> Self {
        Self
    }

    /// # Safety
    ///
    /// `data_start` must be the start of the data of the account given to `of`.
    #[inline(always)]
    pub(super) unsafe fn account(&self, data_start: *mut u8) -> UncheckedAccount {
        let account = data_start.wrapping_sub(core::mem::size_of::<RuntimeAccount>());
        UncheckedAccount {
            // SAFETY: the caller guarantees that an account comes right before `data_start`.
            view: unsafe { AccountView::new_unchecked(account.cast::<RuntimeAccount>()) },
        }
    }
}

#[cfg(kani)]
#[path = "../../../../kani/wrappers/data_borrow.rs"]
mod kani_proofs;
