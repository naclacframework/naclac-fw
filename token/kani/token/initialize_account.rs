//! Kani proofs for the instruction encoding of `src/token/initialize_account.rs`.

use super::*;

/// The data is the discriminator then the owner, for every owner.
#[kani::proof]
fn prove_instruction_data_layout() {
    let owner: [u8; 32] = kani::any();
    let data = initialize_account_data(&Address::new_from_array(owner));
    assert!(data[0] == INITIALIZE_ACCOUNT3);
    assert!(data[1..] == owner);
}
