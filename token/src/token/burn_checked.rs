//! `BurnChecked`: destroys tokens from a token account, checking the mint's
//! decimals, signed by its owner or delegate.

use {
    super::invoke::{checked_amount_data, send_as, CheckedAmount, Role, BURN_CHECKED},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Result},
};

/// The roles of `[source, mint, authority]` in a checked burn.
pub(crate) const BURN_CHECKED_ROLES: [Role; 3] =
    [Role::Writable, Role::Writable, Role::ReadonlySigner];

#[inline(never)]
pub(crate) fn burn_checked_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    from: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    checked: CheckedAmount,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    send_as(
        program,
        [CpiHandle::from(from), CpiHandle::from(mint), authority],
        BURN_CHECKED_ROLES,
        &checked_amount_data(BURN_CHECKED, checked),
        signer_seeds,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/token/burn_checked.rs"]
mod tests;
