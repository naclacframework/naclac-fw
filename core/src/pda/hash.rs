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

/// SHA-256 over the concatenation of `inputs`: the raw PDA hash, before any curve check.
#[inline(always)]
pub(super) fn pda_hash(inputs: &[&[u8]]) -> [u8; 32] {
    #[cfg(not(feature = "pinocchio"))]
    {
        solana_sha256_hasher::hashv(inputs).to_bytes()
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut out = MaybeUninit::<[u8; 32]>::uninit();
        // SAFETY: `sol_sha256` reads `inputs` (`&[u8]` layout) and writes all 32 bytes or aborts.
        unsafe {
            solana_define_syscall::definitions::sol_sha256(
                inputs.as_ptr() as *const u8,
                inputs.len() as u64,
                out.as_mut_ptr().cast::<u8>(),
            );
            out.assume_init()
        }
    }
}

/// The 32 bytes of an address as four native-endian words.
#[inline(always)]
pub(super) fn address_words(bytes: [u8; 32]) -> [u64; 4] {
    // SAFETY: both types are 32 bytes, and every bit pattern is a valid `[u64; 4]`.
    unsafe { core::mem::transmute::<[u8; 32], [u64; 4]>(bytes) }
}

/// Non-constant-time word-by-word compare against `expected`; public addresses only.
#[inline(always)]
pub(super) fn pda_hash_matches(inputs: &[&[u8]], expected: &[u64; 4]) -> bool {
    #[cfg(not(feature = "pinocchio"))]
    {
        let hash: [u64; 4] = address_words(pda_hash(inputs));
        hash == *expected
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut out = MaybeUninit::<[u64; 4]>::uninit();
        let words = out.as_mut_ptr().cast::<u64>();
        // SAFETY: `out` is 8-byte aligned and fully written by `sol_sha256`; volatile
        // reads keep each word compare a separate branch.
        unsafe {
            solana_define_syscall::definitions::sol_sha256(
                inputs.as_ptr() as *const u8,
                inputs.len() as u64,
                words.cast::<u8>(),
            );
            core::ptr::read_volatile(words) == expected[0]
                && core::ptr::read_volatile(words.add(1)) == expected[1]
                && core::ptr::read_volatile(words.add(2)) == expected[2]
                && core::ptr::read_volatile(words.add(3)) == expected[3]
        }
    }
}

#[cfg(all(test, not(feature = "pinocchio")))]
#[path = "../../tests/unit/pda/hash.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/pda/hash.rs"]
mod kani_proofs;
