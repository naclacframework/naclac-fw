//! The Associated Token Program: its addresses here, its instructions in `cpi` and the methods
//! on its program account in `methods`.

use crate::prelude::{
    derive_program_address, find_bump_for_address, matches_program_address, Address, NaclacError,
};

mod cpi;
mod methods;

pub(crate) use cpi::{
    create, create_idempotent, create_idempotent_with_extra_accounts_signed, AtaCpiAccounts,
};
pub use {cpi::MAX_ATA_CREATE_EXTRA_ACCOUNTS, methods::*};

/// Derives the ATA address for `(authority, token_program, mint)` at `bump`.
pub fn derive_ata_address(
    authority: &Address,
    token_program: &Address,
    mint: &Address,
    bump: u8,
) -> Address {
    derive_program_address(
        &[authority.as_ref(), token_program.as_ref(), mint.as_ref()],
        bump,
        &crate::prelude::ASSOCIATED_TOKEN_PROGRAM_ID,
    )
}

/// Verifies that `actual` is the ATA for `(authority, token_program, mint)` at `bump`.
pub fn check_associated_token_address(
    actual: &Address,
    authority: &Address,
    token_program: &Address,
    mint: &Address,
    bump: u8,
) -> core::result::Result<(), NaclacError> {
    if !matches_program_address(
        &[authority.as_ref(), token_program.as_ref(), mint.as_ref()],
        bump,
        &crate::prelude::ASSOCIATED_TOKEN_PROGRAM_ID,
        actual,
    ) {
        return Err(NaclacError::ConstraintSeeds);
    }
    Ok(())
}

/// Finds the ATA bump for `actual`; `actual`'s owner must already be verified as a token program.
pub fn find_associated_token_bump(
    actual: &Address,
    authority: &Address,
    token_program: &Address,
    mint: &Address,
) -> Option<u8> {
    find_bump_for_address(
        &[authority.as_ref(), token_program.as_ref(), mint.as_ref()],
        &crate::prelude::ASSOCIATED_TOKEN_PROGRAM_ID,
        actual,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/associated_token.rs"]
mod tests;
