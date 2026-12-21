//! Kani proofs for `src/wrappers/address_impls.rs`.

use super::*;

/// A `[u8; 32]` converts to an address holding all 32 bytes, without panicking.
#[kani::proof]
fn prove_address_from_32_byte_array() {
    let arr: [u8; 32] = kani::any();
    let addr = arr.address();
    assert_eq!(addr.as_ref_byte_slice(), &arr[..]);
}
