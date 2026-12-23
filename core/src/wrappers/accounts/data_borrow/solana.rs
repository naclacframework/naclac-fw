//! Taking and releasing a data borrow on the solana runtime, where it is the state of the
//! account's `RefCell`.

use {
    super::Access,
    crate::prelude::UncheckedAccount,
    alloc::rc::Rc,
    core::{cell::RefCell, mem::forget},
};

#[inline(always)]
pub(super) fn is_free(info: &UncheckedAccount, access: Access) -> bool {
    match access {
        Access::Exclusive => info.data.try_borrow_mut().is_ok(),
        Access::Shared | Access::Aliased => info.data.try_borrow().is_ok(),
    }
}

/// # Safety
///
/// `is_free` must have accepted `access`, with no borrow taken since.
#[inline(always)]
pub(super) unsafe fn take(info: &UncheckedAccount, access: Access) {
    match access {
        Access::Shared => forget(info.data.try_borrow()),
        Access::Exclusive => forget(info.data.try_borrow_mut()),
        Access::Aliased => {}
    }
}

/// # Safety
///
/// `take` must have been called with this `access`, and not released since. After an exclusive
/// release, pointers into the data must be read again from the account.
#[inline(always)]
pub(super) unsafe fn release(info: &UncheckedAccount, access: Access) {
    match access {
        Access::Shared => {
            if let Ok(guard) = info.data.try_borrow() {
                // SAFETY: dropping this copy releases the borrow whose guard `take` forgot.
                drop(unsafe { core::ptr::read(&guard) });
                drop(guard);
            }
        }
        Access::Exclusive => {
            let cell = Rc::as_ptr(&info.data).cast_mut();
            // SAFETY: the only borrow is the one `take` forgot, so nothing refers to the cell's
            // value. Writing the cell again leaves it unborrowed with the same slice.
            unsafe { cell.write(RefCell::new(core::ptr::read(info.data.as_ptr()))) };
        }
        Access::Aliased => {}
    }
}

/// The data that starts at `data_start`, or `None` when it is not `info`'s.
///
/// # Safety
///
/// Nothing may write to the data while the slice is in use.
#[inline(always)]
pub(super) unsafe fn held_data<'a>(
    data_start: *mut u8,
    info: &UncheckedAccount,
) -> Option<&'a [u8]> {
    let data = info.data_raw();
    // SAFETY: the caller upholds this function's contract.
    (data.cast::<u8>() == data_start).then(|| unsafe { &*data })
}

/// The `UncheckedAccount::raw` of `info` when its data starts at `data_start`, else null.
///
/// # Safety
///
/// None on this runtime; the pinocchio one reads the account before `data_start`.
#[inline(always)]
pub(super) unsafe fn identity(data_start: *mut u8, info: &UncheckedAccount) -> *const () {
    if info.data_raw().cast::<u8>() == data_start {
        info.raw()
    } else {
        core::ptr::null()
    }
}
