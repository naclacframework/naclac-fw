//! `TransferFee`: the extension layouts and fee math, the instruction encodings and the CPI
//! methods, one file each.

mod cpi;
mod instructions;
mod state;

pub use {cpi::*, instructions::*, state::*};

#[cfg(kani)]
use state::ceil_div_u128;

#[cfg(kani)]
#[path = "../../../kani/extensions/transfer_fee.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../../tests/unit/extensions/transfer_fee.rs"]
mod tests;
