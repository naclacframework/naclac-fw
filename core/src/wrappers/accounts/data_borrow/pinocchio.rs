//! `DataBorrow` on the pinocchio runtime, where the borrow is a count in the account's own
//! `borrow_state` byte.

use {
    super::Access,
    crate::prelude::{Result, UncheckedAccount},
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
