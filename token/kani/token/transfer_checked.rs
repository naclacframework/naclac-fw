//! Kani proofs for the instruction encoding of `src/token/transfer_checked.rs`.

use super::*;

/// The data is the discriminator, the amount little-endian, then the decimals.
#[kani::proof]
fn prove_instruction_data_layout() {
    let amount: u64 = kani::any();
    let decimals: u8 = kani::any();
    let data = transfer_checked_data(CheckedTransferParams { amount, decimals });
    assert!(data[0] == TRANSFER_CHECKED);
    assert!(data[1..9] == amount.to_le_bytes());
    assert!(data[9] == decimals);
}
