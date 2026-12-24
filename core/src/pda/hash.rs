//! The hash input of one PDA derivation and the hashes taken over it.

use {super::MAX_PDA_SEEDS, crate::prelude::Address, core::mem::MaybeUninit};

/// The bytes `0..=255` in order, so the one-byte seed of any bump is a `'static` slice.
static BUMP_BYTES: [u8; 256] = {
    let mut table = [0u8; 256];
    let mut index = 0;
    while index < 256 {
        table[index] = index as u8;
        index += 1;
    }
    table
};

#[inline(always)]
fn bump_slice(bump: u8) -> &'static [u8] {
    core::slice::from_ref(&BUMP_BYTES[bump as usize])
}

#[inline(always)]
pub(crate) fn empty_slots<'a>() -> [MaybeUninit<&'a [u8]>; MAX_PDA_SEEDS + 3] {
    [MaybeUninit::uninit(); MAX_PDA_SEEDS + 3]
}

/// Invariant: `slots[..seed_count + 3]` are initialized and `seed_count < MAX_PDA_SEEDS`.
pub(crate) struct PdaHashInputs<'a, 's> {
    slots: &'s mut [MaybeUninit<&'a [u8]>; MAX_PDA_SEEDS + 3],
    seed_count: usize,
}

impl<'a, 's> PdaHashInputs<'a, 's> {
    /// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
    #[inline(always)]
    pub(crate) fn new(
        slots: &'s mut [MaybeUninit<&'a [u8]>; MAX_PDA_SEEDS + 3],
        seeds: &[&'a [u8]],
        bump: u8,
        program_id: &'a Address,
    ) -> Self {
        assert!(
            seeds.len() < MAX_PDA_SEEDS,
            "a PDA takes at most 15 seeds besides the bump"
        );
        let mut n = 0;
        for seed in seeds {
            slots[n].write(*seed);
            n += 1;
        }
        slots[n].write(bump_slice(bump));
        n += 1;
        slots[n].write(program_id.as_ref());
        n += 1;
        slots[n].write(b"ProgramDerivedAddress");
        Self {
            slots,
            seed_count: seeds.len(),
        }
    }

    #[inline(always)]
    pub(crate) fn set_bump(&mut self, bump: u8) {
        self.slots[self.seed_count].write(bump_slice(bump));
    }

    #[inline(always)]
    pub(crate) fn as_slice(&self) -> &[&'a [u8]] {
        // SAFETY: by the type invariant the first `seed_count + 3` slots are initialized, and
        // `MaybeUninit<T>` has the layout of `T`.
        unsafe {
            core::slice::from_raw_parts(self.slots.as_ptr() as *const &'a [u8], self.seed_count + 3)
        }
    }
}

/// SHA-256 over the concatenation of `inputs`, written to `out`: the raw PDA hash as four
/// native-endian words, before any curve check.
#[inline(always)]
pub(super) fn pda_hash<'o>(inputs: &[&[u8]], out: &'o mut MaybeUninit<[u64; 4]>) -> &'o [u64; 4] {
    #[cfg(any(feature = "pinocchio", target_os = "solana"))]
    // SAFETY: `sol_sha256` reads `inputs` (`&[u8]` layout) and writes all 32 bytes or aborts.
    unsafe {
        solana_define_syscall::definitions::sol_sha256(
            inputs.as_ptr() as *const u8,
            inputs.len() as u64,
            out.as_mut_ptr().cast::<u8>(),
        );
    }
    #[cfg(not(any(feature = "pinocchio", target_os = "solana")))]
    {
        let hash = solana_sha256_hasher::hashv(inputs).to_bytes();
        out.write(address_words(hash));
    }
    // SAFETY: `out` was fully written above.
    unsafe { out.assume_init_ref() }
}

/// The 32 bytes of an address as four native-endian words.
#[inline(always)]
pub(super) fn address_words(bytes: [u8; 32]) -> [u64; 4] {
    // SAFETY: both types are 32 bytes, and every bit pattern is a valid `[u64; 4]`.
    unsafe { core::mem::transmute::<[u8; 32], [u64; 4]>(bytes) }
}

/// The bytes of four native-endian words: the inverse of [`address_words`].
#[inline(always)]
pub(super) fn word_bytes(words: [u64; 4]) -> [u8; 32] {
    // SAFETY: both types are 32 bytes, and every bit pattern is a valid `[u8; 32]`.
    unsafe { core::mem::transmute::<[u64; 4], [u8; 32]>(words) }
}

/// Non-constant-time word-by-word compare; public addresses only.
#[inline(always)]
pub(super) fn words_match(words: &[u64; 4], expected: &[u64; 4]) -> bool {
    let words = words.as_ptr();
    // SAFETY: `words` points at four initialized words; volatile reads keep each word compare a
    // separate branch.
    unsafe {
        core::ptr::read_volatile(words) == expected[0]
            && core::ptr::read_volatile(words.add(1)) == expected[1]
            && core::ptr::read_volatile(words.add(2)) == expected[2]
            && core::ptr::read_volatile(words.add(3)) == expected[3]
    }
}

/// Whether the hash of `inputs` is `expected`.
#[inline(always)]
pub(super) fn pda_hash_matches(inputs: &[&[u8]], expected: &[u64; 4]) -> bool {
    words_match(pda_hash(inputs, &mut MaybeUninit::uninit()), expected)
}

#[cfg(all(test, not(feature = "pinocchio")))]
#[path = "../../tests/unit/pda/hash.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/pda/hash.rs"]
mod kani_proofs;
