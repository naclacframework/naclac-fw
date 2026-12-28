//! Kani proofs for the instruction encoding of `src/token/unwrap_lamports.rs`.

use super::*;

/// The data is the discriminator and a zero tag for no amount, else the discriminator, a one tag
/// and the amount little-endian, for every amount.
#[kani::proof]
fn prove_instruction_data_layout() {
    let amount: Option<u64> = kani::any();
    let (data, len) = unwrap_lamports_data(amount);
    assert!(data[0] == UNWRAP_LAMPORTS);
    match amount {
        None => assert!(len == 2 && data[1] == 0),
        Some(amount) => {
            assert!(len == 10 && data[1] == 1);
            assert!(data[2..] == amount.to_le_bytes());
        }
    }
}
