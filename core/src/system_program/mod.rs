//! System Program CPIs (`transfer`, `create_account`, signed and unchecked) and
//! `Program<System>` methods. Checked `create_account*` verify borrows and use
//! `CreateAccountAllowPrefund` (SIMD-0312) for prefunded targets; `_unchecked` sends plain
//! `CreateAccount` and skips borrow checks on pinocchio.

mod accounts;
#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
mod solana;

pub use accounts::{CreateAccountAccounts, SystemTransferAccounts};
#[cfg(feature = "pinocchio")]
pub use self::pinocchio::{
    create_account, create_account_checked_for_init, create_account_signed,
    create_account_signed_unchecked, create_account_unchecked, create_account_unchecked_for_init,
    transfer, transfer_signed, ID,
};
#[cfg(not(feature = "pinocchio"))]
pub use solana::{
    create_account, create_account_signed, create_account_signed_unchecked,
    create_account_unchecked, transfer, transfer_signed, ID,
};
