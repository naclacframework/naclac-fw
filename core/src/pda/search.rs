//! The runtime PDA functions: deriving the address of a known bump, and finding or verifying
//! the canonical bump. The checks are never inlined, so all PDA fields of a program share one
//! copy of the hashing.

use {
    super::hash::{address_words, empty_slots, pda_hash, pda_hash_matches, PdaHashInputs},
    crate::{
        error::NaclacError,
        prelude::{Address, Result},
    },
};

/// Single-hash PDA derivation without curve check; caller must already know `bump`.
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
#[inline(always)]
pub fn derive_program_address(seeds: &[&[u8]], bump: u8, program_id: &Address) -> Address {
    let mut slots = empty_slots();
    let inputs = PdaHashInputs::new(&mut slots, seeds, bump, program_id);
    Address::new_from_array(pda_hash(inputs.as_slice()))
}

/// Whether `seeds` and `bump` derive `expected`, in one hash without a curve check: the caller must
/// already trust `bump`. Panics if `seeds.len() >= MAX_PDA_SEEDS`.
#[inline(never)]
pub fn matches_program_address(
    seeds: &[&[u8]],
    bump: u8,
    program_id: &Address,
    expected: &Address,
) -> bool {
    let mut slots = empty_slots();
    let inputs = PdaHashInputs::new(&mut slots, seeds, bump, program_id);
    pda_hash_matches(inputs.as_slice(), &address_words(expected.to_bytes()))
}

/// Whether the 32 bytes `hash` are not a point on the ed25519 curve, which is what makes a
/// hash a valid PDA.
#[inline(always)]
fn is_off_curve(hash: &[u8; 32]) -> bool {
    const CURVE25519_EDWARDS: u64 = 0;
    // SAFETY: `hash` is a valid 32-byte buffer; syscall returns non-zero when off-curve.
    unsafe {
        solana_define_syscall::definitions::sol_curve_validate_point(
            CURVE25519_EDWARDS,
            hash.as_ptr(),
            core::ptr::null_mut(),
        ) != 0
    }
}

/// Finds the canonical off-curve PDA searching bumps 255..=0.
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
pub fn find_program_address(seeds: &[&[u8]], program_id: &Address) -> Result<(Address, u8)> {
    match search_canonical(seeds, program_id) {
        Some((hash, bump)) => Ok((Address::new_from_array(hash), bump)),
        None => Err(NaclacError::ConstraintSeeds.into()),
    }
}

/// Returns `expected`'s canonical bump if it is the canonical off-curve PDA.
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
#[inline(never)]
pub fn verify_canonical_address(
    seeds: &[&[u8]],
    program_id: &Address,
    expected: &Address,
) -> Option<u8> {
    let (hash, bump) = search_canonical(seeds, program_id)?;
    (address_words(hash) == address_words(expected.to_bytes())).then_some(bump)
}

#[inline(always)]
fn search_canonical(seeds: &[&[u8]], program_id: &Address) -> Option<([u8; 32], u8)> {
    let mut slots = empty_slots();
    let mut inputs = PdaHashInputs::new(&mut slots, seeds, u8::MAX, program_id);
    let mut bump: i16 = 255;
    while bump >= 0 {
        inputs.set_bump(bump as u8);
        let hash = pda_hash(inputs.as_slice());
        if is_off_curve(&hash) {
            return Some((hash, bump as u8));
        }
        bump -= 1;
    }
    None
}

/// Returns the first bump (255..=0) deriving `expected` without a curve check.
/// Sound only for an existing non-System-owned account whose owner is validated.
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
#[inline(never)]
pub fn find_bump_for_address(
    seeds: &[&[u8]],
    program_id: &Address,
    expected: &Address,
) -> Option<u8> {
    let expected_words: [u64; 4] = address_words(expected.to_bytes());
    let mut slots = empty_slots();
    let mut inputs = PdaHashInputs::new(&mut slots, seeds, u8::MAX, program_id);
    let mut bump: i16 = 255;
    while bump >= 0 {
        inputs.set_bump(bump as u8);
        if pda_hash_matches(inputs.as_slice(), &expected_words) {
            return Some(bump as u8);
        }
        bump -= 1;
    }
    None
}
