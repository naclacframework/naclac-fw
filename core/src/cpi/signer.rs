//! `SignerSeeds` and `CpiSigner`: the PDA seeds a CPI signs with, held in the form the runtime's
//! CPI syscall reads.

/// PDA signer seeds (bump included) stored in the runtime syscall layout.
/// Compile-time capped at `MAX_PDA_SEEDS`.
pub struct SignerSeeds<'a, const N: usize> {
    #[cfg(feature = "pinocchio")]
    seeds: [::pinocchio::cpi::Seed<'a>; N],
    #[cfg(not(feature = "pinocchio"))]
    seeds: [&'a [u8]; N],
}

impl<'a, const N: usize> SignerSeeds<'a, N> {
    #[inline(always)]
    pub fn new(parts: [&'a [u8]; N]) -> Self {
        const {
            assert!(
                N <= crate::prelude::MAX_PDA_SEEDS,
                "a PDA takes at most 16 seeds"
            )
        };
        #[cfg(feature = "pinocchio")]
        {
            Self {
                seeds: parts.map(::pinocchio::cpi::Seed::from),
            }
        }
        #[cfg(not(feature = "pinocchio"))]
        {
            Self { seeds: parts }
        }
    }

    /// The signer a `*_signed` CPI takes, borrowing these seeds.
    #[inline(always)]
    pub fn signer(&self) -> CpiSigner<'a, '_> {
        #[cfg(feature = "pinocchio")]
        {
            CpiSigner {
                inner: ::pinocchio::cpi::Signer::from(&self.seeds[..]),
            }
        }
        #[cfg(not(feature = "pinocchio"))]
        {
            CpiSigner { inner: &self.seeds }
        }
    }
}

/// Single PDA signer matching the runtime's signer entry layout.
#[repr(transparent)]
pub struct CpiSigner<'a, 'b> {
    #[cfg(feature = "pinocchio")]
    inner: ::pinocchio::cpi::Signer<'a, 'b>,
    #[cfg(not(feature = "pinocchio"))]
    inner: &'b [&'a [u8]],
}

impl<'a, 'b> CpiSigner<'a, 'b> {
    /// `signers` as pinocchio's own signer slice.
    #[cfg(feature = "pinocchio")]
    #[inline(always)]
    pub fn as_pinocchio<'s>(
        signers: &'s [CpiSigner<'a, 'b>],
    ) -> &'s [::pinocchio::cpi::Signer<'a, 'b>] {
        // SAFETY: `CpiSigner` is `repr(transparent)` over `pinocchio::cpi::Signer`.
        unsafe {
            core::slice::from_raw_parts(
                signers.as_ptr() as *const ::pinocchio::cpi::Signer<'a, 'b>,
                signers.len(),
            )
        }
    }

    /// `signers` as the `&[&[&[u8]]]` the Solana runtime's CPI takes.
    #[cfg(not(feature = "pinocchio"))]
    #[inline(always)]
    pub fn as_seed_slices<'s>(signers: &'s [CpiSigner<'a, 'b>]) -> &'s [&'b [&'a [u8]]] {
        // SAFETY: `CpiSigner` is `repr(transparent)` over `&'b [&'a [u8]]`.
        unsafe {
            core::slice::from_raw_parts(signers.as_ptr() as *const &'b [&'a [u8]], signers.len())
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/signer.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/cpi/signer.rs"]
mod kani_proofs;
