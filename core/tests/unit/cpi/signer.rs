//! Unit tests for `src/cpi/signer.rs`.

use super::{CpiSigner, SignerSeeds};

#[test]
fn a_signer_is_its_seeds_in_order() {
    let prefix: &[u8] = b"pool";
    let id = 7u64.to_le_bytes();
    let bump = [254u8];
    let seeds = SignerSeeds::new([prefix, &id, &bump]);
    let signers = [seeds.signer()];

    #[cfg(feature = "pinocchio")]
    {
        let runtime = CpiSigner::as_pinocchio(&signers);
        assert!(runtime.len() == 1);
        let parts: [&[u8]; 3] = [&seeds.seeds[0], &seeds.seeds[1], &seeds.seeds[2]];
        assert!(parts == [prefix, &id[..], &bump[..]]);
    }
    #[cfg(not(feature = "pinocchio"))]
    {
        let runtime = CpiSigner::as_seed_slices(&signers);
        assert!(runtime == [&[prefix, &id[..], &bump[..]][..]]);
    }
}

#[test]
fn a_signer_has_the_runtime_layout() {
    #[cfg(feature = "pinocchio")]
    {
        assert!(
            core::mem::size_of::<CpiSigner<'_, '_>>()
                == core::mem::size_of::<::pinocchio::cpi::Signer<'_, '_>>()
        );
        assert!(
            core::mem::align_of::<CpiSigner<'_, '_>>()
                == core::mem::align_of::<::pinocchio::cpi::Signer<'_, '_>>()
        );
    }
    #[cfg(not(feature = "pinocchio"))]
    {
        assert!(core::mem::size_of::<CpiSigner<'_, '_>>() == core::mem::size_of::<&[&[u8]]>());
        assert!(
            core::mem::align_of::<CpiSigner<'_, '_>>() == core::mem::align_of::<&[&[u8]]>()
        );
    }
}
