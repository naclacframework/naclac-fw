//! Unit tests for `src/pda/hash.rs`.

use {
    super::{address_words, empty_slots, pda_hash, pda_hash_matches, word_bytes, PdaHashInputs},
    crate::prelude::Address,
    core::mem::MaybeUninit,
};

#[test]
fn the_inputs_are_the_seeds_the_bump_the_program_id_and_the_domain_tag_in_order() {
    let program_id = Address::new_from_array([3u8; 32]);
    let seeds: [&[u8]; 2] = [b"a", b"bc"];
    let mut slots = empty_slots();
    let mut bump = 7;
    let inputs = PdaHashInputs::new(&mut slots, &seeds, &mut bump, &program_id);
    let inputs = inputs.as_slice();
    assert!(inputs.len() == 5);
    assert!(inputs[0] == b"a" && inputs[1] == b"bc");
    assert!(inputs[2] == [7]);
    assert!(inputs[3] == [3u8; 32]);
    assert!(inputs[4] == b"ProgramDerivedAddress");
}

#[test]
fn set_bump_replaces_only_the_bump_slot() {
    let program_id = Address::new_from_array([3u8; 32]);
    let seeds: [&[u8]; 1] = [b"seed"];
    let mut slots = empty_slots();
    let mut first = 255;
    let mut inputs = PdaHashInputs::new(&mut slots, &seeds, &mut first, &program_id);
    inputs.set_bump(4);
    let inputs = inputs.as_slice();
    assert!(inputs.len() == 4);
    assert!(inputs[0] == b"seed" && inputs[1] == [4]);
    assert!(inputs[2] == [3u8; 32] && inputs[3] == b"ProgramDerivedAddress");
}

#[test]
fn every_bump_is_a_one_byte_slice_of_itself() {
    let program_id = Address::default();
    let mut slots = empty_slots();
    let mut first = 0;
    let mut inputs = PdaHashInputs::new(&mut slots, &[], &mut first, &program_id);
    for bump in 0..=u8::MAX {
        inputs.set_bump(bump);
        assert!(inputs.bump() == bump);
        assert!(inputs.as_slice()[0] == [bump]);
    }
}

#[test]
fn fifteen_seeds_fit() {
    let program_id = Address::default();
    let seeds: [&[u8]; 15] = [b"s"; 15];
    let mut slots = empty_slots();
    let mut bump = 1;
    let inputs = PdaHashInputs::new(&mut slots, &seeds, &mut bump, &program_id);
    assert!(inputs.as_slice().len() == 18);
}

#[test]
#[should_panic(expected = "at most 15 seeds")]
fn sixteen_seeds_are_rejected() {
    let program_id = Address::default();
    let seeds: [&[u8]; 16] = [b"s"; 16];
    let mut slots = empty_slots();
    PdaHashInputs::new(&mut slots, &seeds, &mut 1, &program_id);
}

fn hash(inputs: &[&[u8]]) -> [u8; 32] {
    word_bytes(*pda_hash(inputs, &mut MaybeUninit::uninit()))
}

#[test]
fn the_hash_is_the_sha256_of_the_concatenated_inputs() {
    let expected = solana_sha256_hasher::hashv(&[b"seed", &[7]]).to_bytes();
    assert!(hash(&[b"seed", &[7]]) == expected);
}

#[test]
fn address_words_are_the_native_endian_words_of_the_bytes() {
    let mut bytes = [0u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(37).wrapping_add(11);
    }
    let expected = core::array::from_fn(|word| {
        let mut chunk = [0u8; 8];
        chunk.copy_from_slice(&bytes[word * 8..word * 8 + 8]);
        u64::from_ne_bytes(chunk)
    });
    assert_eq!(address_words(bytes), expected);
}

#[test]
fn matches_its_own_hash() {
    let inputs: [&[u8]; 2] = [b"seed", &[7]];
    assert!(pda_hash_matches(&inputs, &address_words(hash(&inputs))));
}

#[test]
fn a_difference_in_any_byte_is_detected() {
    let inputs: [&[u8]; 2] = [b"seed", &[7]];
    let hash = hash(&inputs);
    for i in 0..32 {
        let mut other = hash;
        other[i] ^= 1;
        assert!(!pda_hash_matches(&inputs, &address_words(other)));
    }
}
