//! Reading the accounts (`AccountCursor` for pinocchio), runtime-neutral limits
//! (`slots`), header checks (`header`), 256-slot masks (`masks`), and repeat checks (`duplicates`).
//!
//! Input buffer layout:
//!
//! ```text
//! 8 bytes (u64): number of accounts
//! for each account:
//!   1 byte: dup marker (0xFF = not a dup, otherwise earlier account index)
//!   if dup: 7 bytes padding (8 bytes total)
//!   if not a dup:
//!     3 bytes flags (signer, writable, executable) + 4 bytes padding
//!     32 bytes: address
//!     32 bytes: owner
//!     8 bytes: lamports (u64)
//!     8 bytes: data_len (u64)
//!     data_len bytes: account data
//!     MAX_PERMITTED_DATA_INCREASE bytes: resize buffer
//!     padding to an 8-byte boundary
//!     8 bytes: rent_epoch (u64)
//! 8 bytes (u64): instruction data length
//! instruction data
//! 32 bytes: program_id
//! padding to an 8-byte boundary
//! 8 bytes (u64) per account: address of its record, for a dup that of the earlier account
//! ```

#[cfg(all(feature = "pinocchio", not(feature = "account-walk")))]
mod account_cursor;
mod duplicates;
mod header;
#[cfg(not(feature = "account-walk"))]
mod list;
mod masks;
#[cfg(feature = "pinocchio")]
mod records;
mod slots;
#[cfg(all(feature = "pinocchio", feature = "account-walk"))]
mod walk_cursor;

#[cfg(all(feature = "pinocchio", not(feature = "account-walk")))]
pub use account_cursor::{AccountCursor, AccountList, AccountsRef};
#[cfg(not(feature = "account-walk"))]
pub(crate) use list::list_start;
#[cfg(feature = "pinocchio")]
pub use records::{parse_ix_context, skip_accounts};
#[cfg(all(feature = "pinocchio", feature = "account-walk"))]
pub use walk_cursor::{AccountCursor, AccountList, AccountsRef};
pub use {
    duplicates::DuplicateSlots,
    header::account_header_check,
    masks::{mask_contains, mut_mask_set_bit, AccountBitvec},
    slots::{
        account_count_error, default_lookup_slots, lookup_slots_with, max_lookup_slots,
        MAX_ACCOUNT_ENTRIES, NON_DUP_MARKER,
    },
};
