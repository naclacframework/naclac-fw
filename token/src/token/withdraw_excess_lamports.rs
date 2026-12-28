//! `WithdrawExcessLamports`: moves the lamports above rent out of a mint, token
//! account or multisig owned by a token program, signed by its authority.

use {
    super::invoke::{send_as, Role, WITHDRAW_EXCESS_LAMPORTS},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Result},
};

/// The roles of `[source, destination, authority]` in an excess lamports withdrawal.
pub(crate) const WITHDRAW_EXCESS_LAMPORTS_ROLES: [Role; 3] =
    [Role::Writable, Role::Writable, Role::ReadonlySigner];

#[inline(never)]
pub(crate) fn withdraw_excess_lamports_signed(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    send_as(
        program,
        [
            CpiHandle::from(source),
            CpiHandle::from(destination),
            authority,
        ],
        WITHDRAW_EXCESS_LAMPORTS_ROLES,
        &[WITHDRAW_EXCESS_LAMPORTS],
        signer_seeds,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/token/withdraw_excess_lamports.rs"]
mod tests;
