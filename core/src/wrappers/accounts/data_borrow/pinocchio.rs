//! Taking and releasing a data borrow on the pinocchio runtime, where it is a count in the
//! account's own `borrow_state` byte.

use {super::Access, crate::prelude::UncheckedAccount, ::pinocchio::account::NOT_BORROWED};

#[inline(always)]
pub(super) fn is_free(info: &UncheckedAccount, access: Access) -> bool {
    match access {
        Access::Exclusive => info.view.check_borrow_mut().is_ok(),
        Access::Shared | Access::Aliased => info.view.check_borrow().is_ok(),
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
            Access::Shared => {
                (*account).borrow_state = (*account).borrow_state.wrapping_sub(1);
            }
            Access::Exclusive => (*account).borrow_state = 0,
            Access::Aliased => {}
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
            Access::Shared => {
                (*account).borrow_state = (*account).borrow_state.wrapping_add(1);
            }
            Access::Exclusive => (*account).borrow_state = NOT_BORROWED,
            Access::Aliased => {}
        }
    }
}
