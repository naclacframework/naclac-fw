//! `UnwrapLamports`: moves SOL out of a wrapped SOL token account without
//! closing it, signed by its owner.

use {
    super::invoke::{send_as, Role, UNWRAP_LAMPORTS},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Result},
};

/// The roles of `[source, destination, authority]` in a lamports unwrap.
pub(crate) const UNWRAP_LAMPORTS_ROLES: [Role; 3] =
    [Role::Writable, Role::Writable, Role::ReadonlySigner];

#[inline(never)]
pub(crate) fn unwrap_lamports_signed(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    amount: Option<u64>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let (data, len) = unwrap_lamports_data(amount);
    send_as(
        program,
        [
            CpiHandle::from(source),
            CpiHandle::from(destination),
            authority,
        ],
        UNWRAP_LAMPORTS_ROLES,
        &data[..len],
        signer_seeds,
    )
}

/// The instruction data and its length: `[UNWRAP_LAMPORTS, 0]` for the whole balance, else
/// `[UNWRAP_LAMPORTS, 1, amount]` with the amount little-endian.
#[inline(always)]
pub(crate) fn unwrap_lamports_data(amount: Option<u64>) -> ([u8; 10], usize) {
    let mut data = [0u8; 10];
    data[0] = UNWRAP_LAMPORTS;
    match amount {
        None => (data, 2),
        Some(amount) => {
            data[1] = 1;
            data[2..].copy_from_slice(&amount.to_le_bytes());
            (data, 10)
        }
    }
}

#[cfg(kani)]
#[path = "../../kani/token/unwrap_lamports.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/token/unwrap_lamports.rs"]
mod tests;
