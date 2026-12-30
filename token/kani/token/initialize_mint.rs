//! Kani proofs for the instruction encoding of `src/token/initialize_mint.rs`.

use super::*;

/// Each field is at its place, and no freeze authority leaves the tag and address zero.
#[kani::proof]
fn prove_instruction_data_layout() {
    let decimals: u8 = kani::any();
    let authority: [u8; 32] = kani::any();
    let freeze: [u8; 32] = kani::any();
    let mint_authority = Address::new_from_array(authority);
    let freeze_address = Address::new_from_array(freeze);
    let has_freeze: bool = kani::any();
    let freeze_authority = has_freeze.then_some(&freeze_address);

    let data = initialize_mint_data(decimals, &mint_authority, freeze_authority);
    assert!(data[0] == INITIALIZE_MINT2);
    assert!(data[1] == decimals);
    assert!(data[2..34] == authority);
    assert!(data[34] == u8::from(has_freeze));
    if has_freeze {
        assert!(data[35..] == freeze);
    } else {
        assert!(data[35..] == [0u8; 32]);
    }
}
