//! Kani proofs for `src/cpi/signer.rs`.

use super::{CpiSigner, SignerSeeds};

/// `SignerSeeds::new` preserves every seed's bytes and order.
#[kani::proof]
#[kani::unwind(5)]
fn prove_signer_seeds_keep_every_seed_in_order() {
    let first: [u8; 3] = kani::any();
    let second: [u8; 3] = kani::any();
    let first_len: usize = kani::any();
    let second_len: usize = kani::any();
    kani::assume(first_len <= 3 && second_len <= 3);
    let bump: [u8; 1] = kani::any();

    let seeds = SignerSeeds::new([&first[..first_len], &second[..second_len], &bump]);

    assert!(&*seeds.seeds[0] == &first[..first_len]);
    assert!(&*seeds.seeds[1] == &second[..second_len]);
    assert!(&*seeds.seeds[2] == &bump[..]);
}

/// `CpiSigner::as_pinocchio` preserves slice length.
#[cfg(feature = "pinocchio")]
#[kani::proof]
fn prove_signer_slice_cast_keeps_length() {
    let a: [u8; 2] = kani::any();
    let b: [u8; 2] = kani::any();
    let first = SignerSeeds::new([&a[..]]);
    let second = SignerSeeds::new([&b[..]]);
    let signers = [first.signer(), second.signer()];
    assert!(CpiSigner::as_pinocchio(&signers).len() == 2);
}

/// `CpiSigner::as_seed_slices` preserves every signer's seeds and bytes.
#[cfg(not(feature = "pinocchio"))]
#[kani::proof]
#[kani::unwind(4)]
fn prove_signer_slice_cast_keeps_every_seed() {
    let a: [u8; 2] = kani::any();
    let b: [u8; 2] = kani::any();
    let first = SignerSeeds::new([&a[..], &b[..]]);
    let second = SignerSeeds::new([&b[..]]);
    let signers = [first.signer(), second.signer()];
    let runtime = CpiSigner::as_seed_slices(&signers);
    assert!(runtime.len() == 2);
    assert!(runtime[0].len() == 2);
    assert!(runtime[0][0] == &a[..]);
    assert!(runtime[0][1] == &b[..]);
    assert!(runtime[1].len() == 1);
    assert!(runtime[1][0] == &b[..]);
}
