//! Kani proofs for the instruction encoding of `src/token/set_authority.rs`.

use super::*;

/// Three bytes clear an authority and thirty-five set one.
#[kani::proof]
fn prove_instruction_data_layout() {
    let authority_type = match kani::any::<u8>() % 4 {
        0 => AuthorityType::MintTokens,
        1 => AuthorityType::FreezeAccount,
        2 => AuthorityType::AccountOwner,
        _ => AuthorityType::CloseAccount,
    };
    let new: [u8; 32] = kani::any();
    let new_address = Address::new_from_array(new);
    let has_new: bool = kani::any();

    let (data, len) = instruction_data(authority_type, has_new.then_some(&new_address));
    assert!(data[0] == SET_AUTHORITY);
    assert!(data[1] == authority_type as u8);
    assert!(data[2] == u8::from(has_new));
    if has_new {
        assert!(len == 35);
        assert!(data[3..] == new);
    } else {
        assert!(len == 3);
    }
}
