//! Cross-program invocation: signer seeds, instruction-data buffers, and
//! runtime `invoke*` helpers (checked and `_unchecked`). Pinocchio helpers
//! reject calls exceeding `MAX_CPI_ACCOUNTS`. On both runtimes the checked
//! forms reject a writable account that is borrowed, unless its handle came from
//! the wrapper holding that borrow. They do not check read-only accounts, which a
//! CPI cannot change; `sdk` keeps `solana_cpi`'s check of every account.

mod account_meta;
mod data_buffer;
mod heap_buffer;
mod limits;
mod list;
#[cfg(feature = "pinocchio")]
mod pinocchio;
#[cfg(not(feature = "pinocchio"))]
pub mod sdk;
mod signer;
#[cfg(not(feature = "pinocchio"))]
mod solana;
#[cfg(not(feature = "pinocchio"))]
pub(crate) mod stable;
mod stack_data;

pub use {
    account_meta::AccountMeta,
    data_buffer::CpiDataBuffer,
    heap_buffer::CpiHeapBuffer,
    limits::{
        cpi_account_bound, cpi_account_count_fits, cpi_account_slots, HEAP_CPI, MAX_CPI_ACCOUNTS,
    },
    list::{Covered, CpiInfo, CpiList, CpiMeta},
    signer::{CpiSigner, SignerSeeds},
    stack_data::{with_data, DataBuf, STACK_DATA_LEN},
};

#[cfg(feature = "borsh")]
pub(crate) use stack_data::INLINE_DATA_LEN;
#[cfg(feature = "wincode")]
pub use stack_data::{wincode_stack_len, with_wincode_data};

#[cfg(feature = "wincode")]
pub use heap_buffer::{wincode_cpi_data, wincode_cpi_data_with_tail};

#[cfg(feature = "pinocchio")]
pub use self::pinocchio::{
    invoke_pinocchio, invoke_pinocchio_unchecked, invoke_signed_pinocchio,
    invoke_signed_pinocchio_handles, invoke_signed_pinocchio_handles_unchecked,
    invoke_signed_pinocchio_handles_with_bounds, invoke_signed_pinocchio_listed,
    invoke_signed_pinocchio_paired, invoke_signed_pinocchio_paired_array,
    invoke_signed_pinocchio_paired_array_builtin, invoke_signed_pinocchio_paired_with_bounds,
    invoke_signed_pinocchio_unchecked,
};

#[cfg(not(feature = "pinocchio"))]
pub use solana::{
    invoke, invoke_signed, invoke_signed_accounts, invoke_signed_paired,
    invoke_signed_paired_slice, invoke_signed_parts, invoke_signed_unchecked, invoke_unchecked,
    CpiAccount, MAX_PAIRED_ACCOUNTS,
};

#[cfg(not(feature = "pinocchio"))]
pub(crate) use solana::invoke_signed_builtin_slice;
