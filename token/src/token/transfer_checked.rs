//! `TransferChecked`: moves tokens between two token accounts of one mint,
//! checking the mint's decimals.

#[cfg(feature = "pinocchio")]
use pinocchio::instruction::InstructionAccount;
use {
    super::invoke::{invoke, Role, TRANSFER_CHECKED},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Result},
};

/// The roles of `[source, mint, destination, authority]` in a checked transfer.
pub(crate) const TRANSFER_CHECKED_ROLES: [Role; 4] = [
    Role::Writable,
    Role::Readonly,
    Role::Writable,
    Role::ReadonlySigner,
];

/// Amount and decimals for `transfer_checked_signed`.
#[derive(Copy, Clone, Debug)]
pub(crate) struct CheckedTransferParams {
    pub amount: u64,
    pub decimals: u8,
}

pub(crate) fn transfer_checked(
    program: CpiHandle<'_>,
    from: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    to: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    amount: u64,
    decimals: u8,
) -> Result<()> {
    transfer_checked_signed(
        program,
        from,
        mint,
        to,
        authority,
        CheckedTransferParams { amount, decimals },
        &[],
    )
}

#[inline(never)]
pub(crate) fn transfer_checked_signed(
    program: CpiHandle<'_>,
    from: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    to: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    params: CheckedTransferParams,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = transfer_checked_data(params);

    #[cfg(not(feature = "pinocchio"))]
    {
        invoke(
            program,
            [
                (CpiHandle::from(from), Role::Writable),
                (mint, Role::Readonly),
                (CpiHandle::from(to), Role::Writable),
                (authority, Role::ReadonlySigner),
            ],
            &data,
            signer_seeds,
        )
    }

    #[cfg(feature = "pinocchio")]
    {
        let from = CpiHandle::from(from);
        let to = CpiHandle::from(to);
        let accounts = [
            InstructionAccount::writable(from.info.view.address()),
            InstructionAccount::readonly(mint.info.view.address()),
            InstructionAccount::writable(to.info.view.address()),
            InstructionAccount::readonly_signer(authority.info.view.address()),
        ];
        invoke(
            &program,
            &accounts,
            &[from, mint, to, authority],
            &data,
            signer_seeds,
        )
    }
}

/// `[TRANSFER_CHECKED, amount, decimals]` with the amount little-endian.
#[inline(always)]
pub(crate) fn transfer_checked_data(params: CheckedTransferParams) -> [u8; 10] {
    let CheckedTransferParams { amount, decimals } = params;
    let amount = amount.to_le_bytes();
    [
        TRANSFER_CHECKED,
        amount[0],
        amount[1],
        amount[2],
        amount[3],
        amount[4],
        amount[5],
        amount[6],
        amount[7],
        decimals,
    ]
}

#[cfg(kani)]
#[path = "../../kani/token/transfer_checked.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/token/transfer_checked.rs"]
mod tests;
