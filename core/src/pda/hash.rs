//! The hash input of one PDA derivation and the hashes taken over it.

use {
    super::MAX_PDA_SEEDS,
    crate::prelude::Address,
    core::{cell::Cell, mem::MaybeUninit},
};

#[inline(always)]
pub(crate) fn empty_slots<'a>() -> [MaybeUninit<&'a [u8]>; MAX_PDA_SEEDS + 3] {
    [MaybeUninit::uninit(); MAX_PDA_SEEDS + 3]
}

/// The bump as a one-byte seed.
///
/// # Safety
///
/// The slice must not be read after the next write to `bump`.
#[inline(always)]
unsafe fn bump_slice(bump: &Cell<u8>) -> &[u8] {
    // SAFETY: `bump` is one initialized byte, and the caller stops reading it before a write.
    unsafe { core::slice::from_raw_parts(bump.as_ptr(), 1) }
}

/// Invariant: `slots[..seed_count + 3]` are initialized, `seed_count < MAX_PDA_SEEDS`, and
/// `slots[seed_count]` was made from `bump` after its last write.
pub(crate) struct PdaHashInputs<'a, 's> {
    slots: &'s mut [MaybeUninit<&'a [u8]>; MAX_PDA_SEEDS + 3],
    seed_count: usize,
    bump: &'a Cell<u8>,
}

impl<'a, 's> PdaHashInputs<'a, 's> {
    /// Panics if `seeds.len() >= MAX_PDA_SEEDS`.
    #[inline(always)]
    pub(crate) fn new(
        slots: &'s mut [MaybeUninit<&'a [u8]>; MAX_PDA_SEEDS + 3],
        seeds: &[&'a [u8]],
        bump: &'a mut u8,
        program_id: &'a Address,
    ) -> Self {
        assert!(
            seeds.len() < MAX_PDA_SEEDS,
            "a PDA takes at most 15 seeds besides the bump"
        );
        let bump = Cell::from_mut(bump);
        let mut n = 0;
        for seed in seeds {
            slots[n].write(*seed);
            n += 1;
        }
        // SAFETY: only `set_bump` writes the byte, and it replaces this slice.
        slots[n].write(unsafe { bump_slice(bump) });
        n += 1;
        slots[n].write(program_id.as_ref());
        n += 1;
        slots[n].write(b"ProgramDerivedAddress");
        Self {
            slots,
            seed_count: seeds.len(),
            bump,
        }
    }

    #[inline(always)]
    pub(crate) fn bump(&self) -> u8 {
        self.bump.get()
    }

    #[inline(always)]
    pub(crate) fn set_bump(&mut self, bump: u8) {
        self.bump.set(bump);
        // SAFETY: this replaces the slice made before the write above, and `as_slice` lends no
        // entry past the `&mut self` of this call.
        self.slots[self.seed_count].write(unsafe { bump_slice(self.bump) });
    }

    /// Both lifetimes are the borrow of `self`, so no entry can be held across `set_bump`.
    #[inline(always)]
    pub(crate) fn as_slice(&self) -> &[&[u8]] {
        // SAFETY: by the type invariant the first `seed_count + 3` slots are initialized, and
        // `MaybeUninit<T>` has the layout of `T`.
        unsafe {
            core::slice::from_raw_parts(self.slots.as_ptr() as *const &[u8], self.seed_count + 3)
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
