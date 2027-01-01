//! The runtime half of naclac: the account wrappers, CPI, entrypoint, error and event support
//! that `naclac-derive` output calls into, re-exported through `naclac-lang`.
//!
//! A program picks one runtime and one account-data layout, independently:
//! - Runtime: `solana` (the SDK's `AccountInfo`) or `pinocchio` (`AccountView`, `no_std`).
//! - Layout: `bytemuck` (zero-copy, via `Pod` and `Zeroable`), `wincode`, or `borsh`
//!   (the last two keep heap-allocated types such as `Vec` and `String`; `borsh`
//!   is available on the `solana` runtime only).

#![no_std]

extern crate alloc;
// Host builds link `std` for the panic handler and allocator.
#[cfg(not(target_os = "solana"))]
extern crate std;

#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_account_info;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_address;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_clock;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_instruction;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_msg;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_program_error;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_rent;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_sha256_hasher;
#[cfg(not(feature = "pinocchio"))]
pub extern crate solana_system_interface;

#[cfg(not(any(feature = "solana", feature = "pinocchio")))]
compile_error!(
    "Naclac Error: no runtime is enabled. Enable the `solana` or the `pinocchio` feature \
     (`naclac-lang` enables `pinocchio` by default)."
);

// Cargo features are additive, so dependencies can enable a second layout.
#[cfg(all(feature = "borsh", feature = "wincode"))]
compile_error!(
    "Naclac Error: the `borsh` and `wincode` features are mutually exclusive: a program uses \
     one account-data layout. A dependency may have enabled one; see `cargo tree -e features`."
);
#[cfg(all(feature = "bytemuck", feature = "borsh"))]
compile_error!(
    "Naclac Error: the `bytemuck` and `borsh` features are mutually exclusive: a program uses \
     one account-data layout. If it is not zero-copy, turn off default features on `naclac-lang`."
);
#[cfg(all(feature = "bytemuck", feature = "wincode"))]
compile_error!(
    "Naclac Error: the `bytemuck` and `wincode` features are mutually exclusive: a program uses \
     one account-data layout. If it is not zero-copy, turn off default features on `naclac-lang`."
);

#[cfg(all(feature = "borsh", feature = "pinocchio"))]
compile_error!(
    "Naclac Error: the `borsh` feature is not available with the `pinocchio` runtime. Use \
     `wincode` for heap-allocated accounts, `bytemuck` for zero-copy, or the `solana` runtime \
     for `borsh`."
);

// Referenced by `#[program]` so unforwarded crate features fail on the missing marker.
#[cfg(feature = "solana")]
#[doc(hidden)]
pub const __NACLAC_LANG_HAS_SOLANA_RUNTIME: bool = true;
#[cfg(feature = "pinocchio")]
#[doc(hidden)]
pub const __NACLAC_LANG_HAS_PINOCCHIO_RUNTIME: bool = true;
#[cfg(feature = "bytemuck")]
#[doc(hidden)]
pub const __NACLAC_LANG_HAS_BYTEMUCK_LAYOUT: bool = true;
#[cfg(feature = "borsh")]
#[doc(hidden)]
pub const __NACLAC_LANG_HAS_BORSH_LAYOUT: bool = true;
#[cfg(feature = "wincode")]
#[doc(hidden)]
pub const __NACLAC_LANG_HAS_WINCODE_LAYOUT: bool = true;

#[cfg(feature = "borsh")]
pub extern crate borsh;
#[cfg(feature = "wincode")]
pub extern crate wincode;

#[cfg(feature = "bytemuck")]
pub extern crate bytemuck;

#[cfg(feature = "pinocchio")]
pub use pinocchio;
#[cfg(feature = "pinocchio")]
pub use pinocchio_log;
#[cfg(feature = "pinocchio")]
pub use pinocchio_system;

mod addr;
pub mod address_literal;
mod args;
pub mod base58;
pub mod constraint;
pub mod context;
pub mod cpi;
pub mod cursor;
#[cfg(not(feature = "pinocchio"))]
pub mod entrypoint;
pub mod error;
pub mod event;
mod float_probe;
pub mod heap;
mod log;
mod macros;
#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub mod panic;
mod pda;
pub mod prelude;
pub mod realloc;
mod result;
mod return_data;
mod seeds;
pub mod system_program;
mod sysvar;
mod unchecked_account;
#[cfg(feature = "wincode")]
pub mod wincode_config;
pub mod wrappers;

pub use {naclac_derive::*, return_data::RETURN_DATA_LIMIT};

#[cfg(all(test, miri))]
#[path = "../miri/mod.rs"]
mod miri;
