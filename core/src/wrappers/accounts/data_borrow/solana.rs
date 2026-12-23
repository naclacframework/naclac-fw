//! `DataBorrow` on the solana runtime, where the borrow is the `RefCell` guard itself.

use {
    super::Access,
    crate::prelude::{NaclacError, Result, UncheckedAccount},
    core::{
        cell::{Ref, RefMut},
        mem::ManuallyDrop,
    },
};

type Data = &'static mut [u8];

enum Guard {
    Shared { _guard: Ref<'static, Data> },
    Exclusive { _guard: RefMut<'static, Data> },
    Aliased,
}

/// Keeps its own handle to the account, so a wrapper's public `info` can be reassigned without
/// changing which account the borrow belongs to.
pub(in crate::wrappers::accounts) struct DataBorrow {
    account: UncheckedAccount,
    guard: ManuallyDrop<Guard>,
}

impl DataBorrow {
    #[inline(always)]
    pub(super) fn acquire(info: &UncheckedAccount, access: Access) -> Result<Self> {
        let cell = &info.data_ref().data;
        let failed = NaclacError::AccountBorrowFailed.err(0);
        let guard = match access {
            Access::Shared => Guard::Shared {
                _guard: cell.try_borrow().map_err(|_| failed)?,
            },
            Access::Exclusive => Guard::Exclusive {
                _guard: cell.try_borrow_mut().map_err(|_| failed)?,
            },
            Access::Aliased => {
                drop(cell.try_borrow().map_err(|_| failed)?);
                Guard::Aliased
            }
        };
        Ok(Self {
            account: *info,
            guard: ManuallyDrop::new(guard),
        })
    }

    #[inline(always)]
    pub(super) fn unheld(info: &UncheckedAccount) -> Self {
        Self {
            account: *info,
            guard: ManuallyDrop::new(Guard::Aliased),
        }
    }

    #[inline(always)]
    pub(super) fn access(&self) -> Access {
        match *self.guard {
            Guard::Shared { .. } => Access::Shared,
            Guard::Exclusive { .. } => Access::Exclusive,
            Guard::Aliased => Access::Aliased,
        }
    }

    #[inline(always)]
    pub(super) fn account(&self) -> UncheckedAccount {
        self.account
    }
}
