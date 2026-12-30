//! `InitializeMint2`: initializes a mint account that is already allocated
//! and owned by the token program.

#[cfg(not(feature = "pinocchio"))]
use super::invoke::Role;
#[cfg(feature = "pinocchio")]
use pinocchio::instruction::InstructionAccount;
use {
    super::invoke::{invoke, INITIALIZE_MINT2},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, Result},
};

/// `InitializeMint2`: no account of it signs, so it takes no signer seeds.
#[inline(never)]
pub(crate) fn initialize_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    decimals: u8,
    mint_authority: &Address,
    freeze_authority: Option<&Address>,
) -> Result<()> {
    let data = initialize_mint_data(decimals, mint_authority, freeze_authority);

    #[cfg(not(feature = "pinocchio"))]
    {
        invoke(
            program,
            [(CpiHandle::from(mint), Role::Writable)],
            &data,
            &[],
        )
    }

    #[cfg(feature = "pinocchio")]
    {
        let mint = CpiHandle::from(mint);
        let accounts = [InstructionAccount::writable(mint.info.view.address())];
        invoke(&program, &accounts, &[mint], &data, &[])
    }
}

/// `[INITIALIZE_MINT2, decimals, mint_authority, freeze tag, freeze_authority]`.
/// With no freeze authority the tag and the 32 bytes after it are zero.
pub(crate) fn initialize_mint_data(
    decimals: u8,
    mint_authority: &Address,
    freeze_authority: Option<&Address>,
) -> [u8; 67] {
    let mut data = [0u8; 67];
    data[0] = INITIALIZE_MINT2;
    data[1] = decimals;
    let mint_authority: &[u8] = mint_authority.as_ref();
    data[2..34].copy_from_slice(mint_authority);
    if let Some(freeze) = freeze_authority {
        let freeze: &[u8] = freeze.as_ref();
        data[34] = 1;
        data[35..].copy_from_slice(freeze);
    }
    data
}

#[cfg(kani)]
#[path = "../../kani/token/initialize_mint.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/token/initialize_mint.rs"]
mod tests;
