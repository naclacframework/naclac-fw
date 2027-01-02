//! Checks on the mints the AMM's instructions receive that the framework's
//! declarative constraints do not cover.

use naclac_lang::prelude::*;

/// Whether `a` sorts strictly before `b` as raw bytes.
pub fn is_ascending(a: &Address, b: &Address) -> bool {
    let a: &[u8] = a.as_ref();
    let b: &[u8] = b.as_ref();
    a < b
}
