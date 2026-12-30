//! Kani proofs for the instruction encoding of `src/token/set_authority.rs`.

use super::*;

/// Three bytes clear an authority and thirty-five set one.
#[kani::proof]
fn prove_instruction_data_layout() {
    let authority_type: u8 = kani::any();
    let new: [u8; 32] = kani::any();
    let new_address = Address::new_from_array(new);
    let has_new: bool = kani::any();

    let (data, len) = set_authority_data(authority_type, has_new.then_some(&new_address));
    assert!(data[0] == SET_AUTHORITY);
    assert!(data[1] == authority_type);
    assert!(data[2] == u8::from(has_new));
    if has_new {
        assert!(len == 35);
        assert!(data[3..] == new);
    } else {
        assert!(len == 3);
    }
}
