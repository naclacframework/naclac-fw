//! The runtime PDA functions: deriving the address of a known bump, and finding or verifying
//! the canonical bump. The checks are never inlined, so all PDA fields of a program share one
//! copy of the hashing.

use {
    super::hash::{
        address_words, empty_slots, pda_hash, pda_hash_matches, word_bytes, words_match,
        PdaHashInputs,
    },
    crate::{
        error::NaclacError,
        prelude::{Address, Result},
    },
    core::mem::MaybeUninit,
};

/// Single-hash PDA derivation without curve check; caller must already know `bump`.
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
#[inline(always)]
pub fn derive_program_address(seeds: &[&[u8]], bump: u8, program_id: &Address) -> Address {
    let mut slots = empty_slots();
    let inputs = PdaHashInputs::new(&mut slots, seeds, bump, program_id);
    let mut out = MaybeUninit::uninit();
    Address::new_from_array(word_bytes(*pda_hash(inputs.as_slice(), &mut out)))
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
fn is_off_curve(hash: &[u64; 4]) -> bool {
    const CURVE25519_EDWARDS: u64 = 0;
    // SAFETY: `hash` is a valid 32-byte buffer; syscall returns non-zero when off-curve.
    unsafe {
        solana_define_syscall::definitions::sol_curve_validate_point(
            CURVE25519_EDWARDS,
            hash.as_ptr().cast::<u8>(),
            core::ptr::null_mut(),
        ) != 0
    }
}

/// Finds the canonical off-curve PDA searching bumps 255..=0.
/// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
pub fn find_program_address(seeds: &[&[u8]], program_id: &Address) -> Result<(Address, u8)> {
    let mut out = MaybeUninit::uninit();
    match search_canonical(seeds, program_id, &mut out) {
        Some((hash, bump)) => Ok((Address::new_from_array(word_bytes(*hash)), bump)),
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
    let mut out = MaybeUninit::uninit();
    let (hash, bump) = search_canonical(seeds, program_id, &mut out)?;
    words_match(hash, &address_words(expected.to_bytes())).then_some(bump)
}

/// The first off-curve hash searching bumps 255..=0, written to `out`, and its bump.
#[inline(always)]
fn search_canonical<'o>(
    seeds: &[&[u8]],
    program_id: &Address,
    out: &'o mut MaybeUninit<[u64; 4]>,
) -> Option<(&'o [u64; 4], u8)> {
    let mut slots = empty_slots();
    let mut inputs = PdaHashInputs::new(&mut slots, seeds, u8::MAX, program_id);
    let mut bump: i16 = 255;
    while bump >= 0 {
        inputs.set_bump(bump as u8);
        if is_off_curve(pda_hash(inputs.as_slice(), out)) {
            // SAFETY: `pda_hash` just wrote `out`.
            return Some((unsafe { out.assume_init_ref() }, bump as u8));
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
