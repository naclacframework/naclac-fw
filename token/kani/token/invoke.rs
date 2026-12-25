//! Kani proofs for the shared instruction encoding of `src/token/invoke.rs`.

use super::*;

/// The data is the discriminator then the amount little-endian, for every amount.
#[kani::proof]
fn prove_amount_data_layout() {
    let discriminator: u8 = kani::any();
    let amount: u64 = kani::any();
    let data = amount_data(discriminator, amount);
    assert!(data[0] == discriminator);
    assert!(data[1..] == amount.to_le_bytes());
}
