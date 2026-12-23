//! `DataBorrow` on the pinocchio runtime, where the borrow is a count in the account's own
//! `borrow_state` byte.

use {
    super::Access,
    crate::prelude::{Result, UncheckedAccount},
    ::pinocchio::account::NOT_BORROWED,
};

/// Keeps its own handle to the account, so reassigning a wrapper's public `info` cannot make it
/// release another account's borrow.
pub(in crate::wrappers::accounts) struct DataBorrow {
    account: UncheckedAccount,
    access: Access,
}

impl DataBorrow {
    #[inline(always)]
    pub(super) fn acquire(info: &UncheckedAccount, access: Access) -> Result<Self> {
        match access {
            Access::Shared => core::mem::forget(info.try_borrow_data()?),
            Access::Exclusive => core::mem::forget(info.try_borrow_mut_data()?),
            Access::Aliased => info.view.check_borrow()?,
        }
        Ok(Self {
            account: *info,
            access,
        })
    }

    #[inline(always)]
    pub(super) fn unheld(info: &UncheckedAccount) -> Self {
        Self {
            account: *info,
            access: Access::Aliased,
        }
    }

    #[inline(always)]
    pub(super) fn access(&self) -> Access {
        self.access
    }

    #[inline(always)]
    pub(super) fn account(&self) -> UncheckedAccount {
        self.account
    }
}

impl Drop for DataBorrow {
    #[inline(always)]
    fn drop(&mut self) {
        let account = self.account.view.account_mut_ptr();
        // SAFETY: `acquire` took the borrow and forgot its guard, so it is released only here,
        // the way the guard's own `Drop` does it.
        unsafe {
            match self.access {
                Access::Shared => {
                    (*account).borrow_state = (*account).borrow_state.wrapping_add(1);
                }
                Access::Exclusive => (*account).borrow_state = NOT_BORROWED,
                Access::Aliased => {}
            }
        }
    }
}
