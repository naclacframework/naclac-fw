//! `ApproveChecked`: lets a delegate spend up to an amount from a token account,
//! checking the mint and its decimals, signed by the owner.

use {
    super::invoke::{checked_amount_data, send_as, CheckedAmount, Role, APPROVE_CHECKED},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Result},
};

/// The roles of `[source, mint, delegate, owner]` in a checked approval.
pub(crate) const APPROVE_CHECKED_ROLES: [Role; 4] = [
    Role::Writable,
    Role::Readonly,
    Role::Readonly,
    Role::ReadonlySigner,
];

#[inline(never)]
pub(crate) fn approve_checked_signed(
    program: CpiHandle<'_>,
    to: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    delegate: CpiHandle<'_>,
    authority: CpiHandle<'_>,
    checked: CheckedAmount,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    send_as(
        program,
        [CpiHandle::from(to), mint, delegate, authority],
        APPROVE_CHECKED_ROLES,
        &checked_amount_data(APPROVE_CHECKED, checked),
        signer_seeds,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/token/approve_checked.rs"]
mod tests;
