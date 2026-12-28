//! `MintToChecked`: mints new tokens to a token account, checking the mint's
//! decimals, signed by the mint authority.

use {
    super::invoke::{checked_amount_data, send_as, CheckedAmount, Role, MINT_TO_CHECKED},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Result},
};

/// The roles of `[mint, destination, authority]` in a checked mint.
pub(crate) const MINT_TO_CHECKED_ROLES: [Role; 3] =
    [Role::Writable, Role::Writable, Role::ReadonlySigner];

#[inline(never)]
pub(crate) fn mint_to_checked_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    to: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    checked: CheckedAmount,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    send_as(
        program,
        [CpiHandle::from(mint), CpiHandle::from(to), authority],
        MINT_TO_CHECKED_ROLES,
        &checked_amount_data(MINT_TO_CHECKED, checked),
        signer_seeds,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/token/mint_to_checked.rs"]
mod tests;
