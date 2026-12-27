//! Fixed test keypairs.

use naclac_client::{grind_u64, Keypair};

/// The keypair with the fixed secret numbered `index`, so every run derives the
/// same addresses and reports the same compute units.
pub fn fixed_keypair(index: u64) -> Keypair {
    let mut secret = [1u8; 32];
    secret[..8].copy_from_slice(&index.to_le_bytes());
    Keypair::new_from_array(secret)
}

/// The first `fixed_keypair` that `accepts` holds for.
pub fn ground_keypair(accepts: impl Fn(&Keypair) -> bool) -> Keypair {
    fixed_keypair(grind_u64(|index| accepts(&fixed_keypair(index))))
}
