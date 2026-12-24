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
    if access == Access::EXCLUSIVE {
        info.data.try_borrow_mut().is_ok()
    } else {
        info.data.try_borrow().is_ok()
    }
}

/// # Safety
///
/// `is_free` must have accepted `access`, with no borrow taken since.
#[inline(always)]
pub(super) unsafe fn take(info: &UncheckedAccount, access: Access) {
    match access {
        Access::SHARED => forget(info.data.try_borrow()),
        Access::EXCLUSIVE => forget(info.data.try_borrow_mut()),
        _ => {}
    }
}

/// # Safety
///
/// `take` must have been called with this `access`, and not released since. After an exclusive
/// release, pointers into the data must be read again from the account.
#[inline(always)]
pub(super) unsafe fn release(info: &UncheckedAccount, access: Access) {
    match access {
        Access::SHARED => {
            if let Ok(guard) = info.data.try_borrow() {
                // SAFETY: dropping this copy releases the borrow whose guard `take` forgot.
                drop(unsafe { core::ptr::read(&guard) });
                drop(guard);
            }
        }
        Access::EXCLUSIVE => {
            let cell = Rc::as_ptr(&info.data).cast_mut();
            // SAFETY: the only borrow is the one `take` forgot, so nothing refers to the cell's
            // value. Writing the cell again leaves it unborrowed with the same slice.
            unsafe { cell.write(RefCell::new(core::ptr::read(info.data.as_ptr()))) };
        }
        _ => {}
    }
}

/// Finds the held account again. An account's `RefCell` cannot be reached from its data pointer,
/// so this keeps the account's handle.
pub(super) struct Source(UncheckedAccount);

impl Source {
    #[inline(always)]
    pub(super) fn of(info: &UncheckedAccount) -> Self {
        Self(*info)
    }

    /// # Safety
    ///
    /// None on this runtime; the pinocchio one reads the account before `data_start`.
    #[inline(always)]
    pub(super) unsafe fn account(&self, _data_start: *mut u8) -> UncheckedAccount {
        self.0
    }
}
