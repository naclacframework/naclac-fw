//! `UncheckedAccount` on the solana runtime: a `Copy` handle to one input account, laid out
//! as the SDK's `AccountInfo`.

use crate::prelude::{Address, Result};

/// Mirrors `solana_account_info::AccountInfo`'s layout; field order must stay identical for CPI.
#[derive(Clone)]
#[repr(C)]
pub struct UncheckedAccountData {
    pub key: &'static Address,
    pub lamports: alloc::rc::Rc<core::cell::RefCell<&'static mut u64>>,
    pub data: alloc::rc::Rc<core::cell::RefCell<&'static mut [u8]>>,
    pub owner: &'static Address,
    pub _unused: u64,
    pub is_signer: bool,
    pub is_writable: bool,
    pub executable: bool,
}

/// `Copy` handle to an input account. Sound as `'static` because the entrypoint account list is
/// never freed during the program run.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct UncheckedAccount(pub(crate) &'static UncheckedAccountData);

impl core::ops::Deref for UncheckedAccount {
    type Target = UncheckedAccountData;
    #[inline(always)]
    fn deref(&self) -> &UncheckedAccountData {
        self.0
    }
}

impl UncheckedAccount {
    #[inline(always)]
    pub fn from_data(data: &'static UncheckedAccountData) -> Self {
        Self(data)
    }

    #[inline(always)]
    pub fn data_ref(&self) -> &'static UncheckedAccountData {
        self.0
    }
}

/// Returns leaked handles in order; allocates only when `accounts` is non-empty.
#[doc(hidden)]
#[inline(never)]
pub fn account_handles(accounts: &'static [UncheckedAccountData]) -> &'static [UncheckedAccount] {
    accounts
        .iter()
        .map(UncheckedAccount::from_data)
        .collect::<crate::prelude::Vec<UncheckedAccount>>()
        .leak()
}

impl UncheckedAccount {
    #[inline(always)]
    pub fn is_signer(&self) -> bool {
        self.0.is_signer
    }

    #[inline(always)]
    pub fn is_writable(&self) -> bool {
        self.0.is_writable
    }

    #[inline(always)]
    pub fn is_executable(&self) -> bool {
        self.0.executable
    }

    #[inline(always)]
    pub fn owner(&self) -> Address {
        *self.0.owner
    }

    /// Inherent so `Deref` cannot reach the panicking SDK method; returns `AccountBorrowFailed`.
    pub fn data_is_empty(&self) -> Result<bool> {
        Ok(self.try_borrow_data()?.is_empty())
    }

    /// Inherent so `Deref` cannot reach the panicking SDK method; returns `AccountBorrowFailed`.
    pub fn data_len(&self) -> Result<usize> {
        Ok(self.try_borrow_data()?.len())
    }

    pub fn try_borrow_data(
        &self,
    ) -> Result<core::cell::Ref<'_, [u8]>, solana_program_error::ProgramError> {
        self.data
            .try_borrow()
            .map(|r| core::cell::Ref::map(r, |d| &**d))
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    pub fn try_borrow_mut_data(
        &self,
    ) -> Result<core::cell::RefMut<'_, [u8]>, solana_program_error::ProgramError> {
        self.data
            .try_borrow_mut()
            .map(|r| core::cell::RefMut::map(r, |d| &mut **d))
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    /// # Safety
    ///
    /// Returned `AccountInfo` borrows the entrypoint account list and must not outlive the run.
    #[inline(always)]
    pub unsafe fn to_lifetime<'info>(&self) -> solana_account_info::AccountInfo<'info> {
        core::mem::transmute::<UncheckedAccountData, solana_account_info::AccountInfo<'info>>(
            self.0.clone(),
        )
    }

    pub fn sub_lamports(&self, amount: u64) -> Result<()> {
        let mut lamports = self
            .lamports
            .try_borrow_mut()
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))?;
        **lamports = lamports
            .checked_sub(amount)
            .ok_or(crate::error::NaclacError::InsufficientFunds.err(0))?;
        Ok(())
    }

    pub fn add_lamports(&self, amount: u64) -> Result<()> {
        let mut lamports = self
            .lamports
            .try_borrow_mut()
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))?;
        **lamports = lamports
            .checked_add(amount)
            .ok_or(crate::error::NaclacError::ArithmeticOverflow.err(0))?;
        Ok(())
    }

    /// Inherent so `Deref` cannot reach the panicking SDK method; returns `AccountBorrowFailed`.
    pub fn lamports(&self) -> Result<u64> {
        self.lamports
            .try_borrow()
            .map(|lamports| **lamports)
            .map_err(|_| crate::error::NaclacError::AccountBorrowFailed.err(0))
    }

    pub fn assign(&self, new_owner: &Address) {
        unsafe {
            let solana_info = self.to_lifetime();
            solana_info.assign(core::mem::transmute::<&Address, &solana_address::Address>(
                new_owner,
            ));
        }
    }

    pub fn address(&self) -> Address {
        *self.key
    }

    /// Resizes account data via `solana_account_info::AccountInfo::resize`.
    pub fn resize(&self, new_len: usize) -> Result<()> {
        unsafe { self.to_lifetime().resize(new_len) }
            .map_err(|_| crate::error::NaclacError::InvalidRealloc.err(0))
    }
}
