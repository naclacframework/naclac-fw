//! Kani proofs for `src/state/`.

use super::*;

/// Proves `read_coption_address` never panics for an in-bounds 36-byte window.
#[kani::proof]
fn prove_read_coption_address_within_contract_never_panics() {
    let data: [u8; 165] = kani::any();
    let tag_offset: usize = kani::any();
    kani::assume(tag_offset <= data.len() - 36);
    let _ = read_coption_address(&data, tag_offset);
}

/// Proves `read_coption_address` returns `Some` only for the canonical `[1, 0, 0, 0]` tag.
#[kani::proof]
fn prove_read_coption_address_correctness() {
    let data: [u8; 36] = kani::any();
    let result = read_coption_address(&data, 0);
    if data[0..4] == [1u8, 0, 0, 0] {
        let got: Option<[u8; 32]> = result.map(|a| a.as_ref().try_into().unwrap());
        assert_eq!(got, Some(data[4..36].try_into().unwrap()));
    } else {
        assert!(
            result.is_none(),
            "any tag other than the canonical Some encoding must decode as None"
        );
    }
}

/// Proves `is_canonical_coption_tag` matches only `[0, 0, 0, 0]` and `[1, 0, 0, 0]`.
#[kani::proof]
fn prove_is_canonical_coption_tag_correctness() {
    let tag: [u8; 4] = kani::any();
    let expected = tag == [0u8, 0, 0, 0] || tag == [1u8, 0, 0, 0];
    assert_eq!(is_canonical_coption_tag(&tag), expected);
}

/// Proves `validate_token_account_layout` never panics on 165-byte input.
#[kani::proof]
fn prove_validate_token_account_layout_never_panics() {
    let data: [u8; 165] = kani::any();
    let exact_len: bool = kani::any();
    let _ = validate_token_account_layout(&data, exact_len);
}

/// Proves `validate_token_account_layout` never panics with trailing TLV bytes.
#[kani::proof]
fn prove_validate_token_account_layout_with_extensions_never_panics() {
    let data: [u8; 200] = kani::any();
    let _ = validate_token_account_layout(&data, false);
}

/// An accepted token account is initialized or frozen and has only canonical `COption` tags.
#[kani::proof]
fn prove_an_accepted_token_account_is_initialized() {
    let data: [u8; 165] = kani::any();
    if validate_token_account_layout(&data, true).is_ok() {
        assert!(data[108] == 1 || data[108] == 2);
        assert!(is_canonical_coption_tag(&data[72..76]));
        assert!(is_canonical_coption_tag(&data[109..113]));
        assert!(is_canonical_coption_tag(&data[129..133]));
    }
}

/// Proves `validate_mint_layout` never panics on 82-byte input.
#[kani::proof]
fn prove_validate_mint_layout_never_panics() {
    let data: [u8; 82] = kani::any();
    let exact_len: bool = kani::any();
    let _ = validate_mint_layout(&data, exact_len);
}

/// Proves `validate_mint_layout` never panics with trailing bytes.
#[kani::proof]
fn prove_validate_mint_layout_with_extensions_never_panics() {
    let data: [u8; 200] = kani::any();
    let _ = validate_mint_layout(&data, false);
}

/// No bytes of a multisig's length are accepted as a token account.
#[kani::proof]
fn prove_a_multisig_is_never_a_token_account() {
    let data: [u8; MULTISIG_LEN] = kani::any();
    assert!(validate_token_account_layout(&data, false).is_err());
}

/// Bytes accepted as a mint are 82 long, or carry the mint account type at byte 165.
#[kani::proof]
fn prove_an_accepted_mint_has_a_mint_length_and_type() {
    let data: [u8; 200] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= data.len());
    if validate_mint_layout(&data[..len], false).is_ok() {
        assert!(len == 82 || (len > 165 && data[165] == 1));
    }
}

/// An accepted mint is initialized and has only canonical `COption` tags.
#[kani::proof]
fn prove_an_accepted_mint_is_initialized() {
    let data: [u8; 82] = kani::any();
    if validate_mint_layout(&data, true).is_ok() {
        assert!(data[45] == 1);
        assert!(is_canonical_coption_tag(&data[0..4]));
        assert!(is_canonical_coption_tag(&data[46..50]));
    }
}

/// Every `TokenAccount` accessor reads its own field of any 165 bytes.
#[kani::proof]
fn prove_token_account_accessors_read_their_fields() {
    let data: [u8; 165] = kani::any();
    let account = TokenAccount(data);
    assert!(account.mint().to_bytes() == data[0..32]);
    assert!(account.owner().to_bytes() == data[32..64]);
    assert!(account.amount().to_le_bytes() == data[64..72]);
    assert!(account.delegate() == read_coption_address(&data, 72));
    assert!(account.state() == data[108]);
    assert!(account.is_frozen() == (data[108] == 2));
    assert!(account.is_native().is_some() == (data[109..113] == [1u8, 0, 0, 0]));
    if let Some(reserve) = account.is_native() {
        assert!(reserve.to_le_bytes() == data[113..121]);
    }
    assert!(account.delegated_amount().to_le_bytes() == data[121..129]);
    assert!(account.close_authority() == read_coption_address(&data, 129));
}

/// Every `Mint` accessor reads its own field of any 82 bytes.
#[kani::proof]
fn prove_mint_accessors_read_their_fields() {
    let data: [u8; 82] = kani::any();
    let mint = Mint(data);
    assert!(mint.mint_authority() == read_coption_address(&data, 0));
    assert!(mint.supply().to_le_bytes() == data[36..44]);
    assert!(mint.decimals() == data[44]);
    assert!(mint.is_initialized() == (data[45] != 0));
    assert!(mint.freeze_authority() == read_coption_address(&data, 46));
}

/// Proves the `TokenAccount` checks never panic on any length up to 165.
#[kani::proof]
fn prove_token_account_checks_never_panic() {
    let data: [u8; 165] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= data.len());
    let expected: Address = Address::new_from_array(kani::any());
    let _ = TokenAccount::check_mint(&data[..len], &expected);
    let _ = TokenAccount::check_authority(&data[..len], &expected);
    let _ = TokenAccount::check_delegate(&data[..len], None);
    let _ = TokenAccount::check_delegate(&data[..len], Some(&expected));
    let _ = TokenAccount::check_close_authority(&data[..len], None);
    let _ = TokenAccount::check_close_authority(&data[..len], Some(&expected));
}

/// Proves the `Mint` checks never panic on any length up to 82.
#[kani::proof]
fn prove_mint_checks_never_panic() {
    let data: [u8; 82] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= data.len());
    let expected: Address = Address::new_from_array(kani::any());
    let expected_decimals: u8 = kani::any();
    let _ = Mint::check_decimals(&data[..len], expected_decimals);
    let _ = Mint::check_authority(&data[..len], None);
    let _ = Mint::check_authority(&data[..len], Some(&expected));
    let _ = Mint::check_freeze_authority(&data[..len], None);
    let _ = Mint::check_freeze_authority(&data[..len], Some(&expected));
}

/// Proves `TokenAccount::check_mint` succeeds iff bytes `0..32` equal `expected`.
#[kani::proof]
fn prove_check_mint_correctness() {
    let data: [u8; 165] = kani::any();
    let expected: Address = Address::new_from_array(kani::any());
    let result = TokenAccount::check_mint(&data, &expected);
    assert!(result.is_ok() == (expected.to_bytes() == data[0..32]));
}

/// Proves `TokenAccount::check_authority` succeeds iff bytes `32..64` equal `expected`.
#[kani::proof]
fn prove_check_token_authority_correctness() {
    let data: [u8; 165] = kani::any();
    let expected: Address = Address::new_from_array(kani::any());
    let result = TokenAccount::check_authority(&data, &expected);
    assert!(result.is_ok() == (expected.to_bytes() == data[32..64]));
}

/// Proves the checks of the optional `TokenAccount` roles succeed iff the option is set and holds
/// `expected`, or is unset and nobody is expected.
#[kani::proof]
fn prove_check_token_roles_correctness() {
    let data: [u8; 165] = kani::any();
    let expected: Address = Address::new_from_array(kani::any());
    let delegate = data[72..76] == [1u8, 0, 0, 0] && expected.to_bytes() == data[76..108];
    assert!(TokenAccount::check_delegate(&data, Some(&expected)).is_ok() == delegate);
    assert!(TokenAccount::check_delegate(&data, None).is_ok() == (data[72..76] == [0u8; 4]));
    let closer = data[129..133] == [1u8, 0, 0, 0] && expected.to_bytes() == data[133..165];
    assert!(TokenAccount::check_close_authority(&data, Some(&expected)).is_ok() == closer);
    let nobody = TokenAccount::check_close_authority(&data, None).is_ok();
    assert!(nobody == (data[129..133] == [0u8; 4]));
}

/// Proves the checks for a mint without authorities succeed iff the option is unset.
#[kani::proof]
fn prove_check_mint_without_authorities_correctness() {
    let data: [u8; 82] = kani::any();
    assert!(Mint::check_authority(&data, None).is_ok() == (data[0..4] == [0u8; 4]));
    let freeze = Mint::check_freeze_authority(&data, None).is_ok();
    assert!(freeze == (data[46..50] == [0u8; 4]));
}

/// Proves `Mint::check_decimals` succeeds iff byte `44` equals `expected`.
#[kani::proof]
fn prove_check_decimals_correctness() {
    let data: [u8; 82] = kani::any();
    let expected: u8 = kani::any();
    assert!(Mint::check_decimals(&data, expected).is_ok() == (data[44] == expected));
}

/// Proves the two `Mint` authority checks succeed iff the option is set and holds `expected`.
#[kani::proof]
fn prove_check_mint_authorities_correctness() {
    let data: [u8; 82] = kani::any();
    let expected: Address = Address::new_from_array(kani::any());
    let mint = data[0..4] == [1u8, 0, 0, 0] && expected.to_bytes() == data[4..36];
    assert!(Mint::check_authority(&data, Some(&expected)).is_ok() == mint);
    let freeze = data[46..50] == [1u8, 0, 0, 0] && expected.to_bytes() == data[50..82];
    assert!(Mint::check_freeze_authority(&data, Some(&expected)).is_ok() == freeze);
}
