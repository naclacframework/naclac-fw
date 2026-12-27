//! The transfer fee instructions: their data, account roles and sends.

use {
    super::super::instruction::{send_as, AUTHORIZED, SETUP},
    crate::{
        prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Result},
        token::{
            invoke::{send_counted, Role},
            TRANSFER_CHECKED_ROLES,
        },
    },
};

/// Max source accounts per harvest/withdraw batch (keeps total accounts under the 32-account cap).
pub const MAX_TRANSFER_FEE_SOURCE_ACCOUNTS: usize = 16;

/// Params for `transfer_checked_with_fee(_signed)`. `fee` must match
/// `TransferFeeConfig::calculate_fee` (or `0` for mints without transfer fees).
#[derive(Copy, Clone, Debug)]
pub struct TransferCheckedWithFeeParams {
    pub amount: u64,
    pub decimals: u8,
    pub fee: u64,
}

/// The roles of `[mint, destination, withdraw authority]`.
pub(crate) const WITHDRAW_FROM_MINT_ROLES: [Role; 3] =
    [Role::Writable, Role::Writable, Role::ReadonlySigner];

pub(crate) const HARVEST_DATA: [u8; 2] = [26, 4];
pub(crate) const WITHDRAW_FROM_MINT_DATA: [u8; 2] = [26, 2];

/// `[26, 3, number of source accounts]`.
pub(crate) fn withdraw_from_accounts_data(sources: u8) -> [u8; 3] {
    [26, 3, sources]
}

/// `[26, 0]`, each authority as `0` or `1` and the address, the basis points and the maximum
/// fee, with the number of bytes used.
pub(crate) fn transfer_fee_setup_data(
    transfer_fee_config_authority: Option<&Address>,
    withdraw_withheld_authority: Option<&Address>,
    transfer_fee_basis_points: u16,
    maximum_fee: u64,
) -> ([u8; 78], usize) {
    let mut data = [0u8; 78];
    data[0] = 26;
    let mut len = 2;
    for authority in [transfer_fee_config_authority, withdraw_withheld_authority] {
        if let Some(authority) = authority {
            data[len] = 1;
            data[len + 1..len + 33].copy_from_slice(authority.as_ref());
            len += 33;
        } else {
            len += 1;
        }
    }
    data[len..len + 2].copy_from_slice(&transfer_fee_basis_points.to_le_bytes());
    data[len + 2..len + 10].copy_from_slice(&maximum_fee.to_le_bytes());
    (data, len + 10)
}

/// `[26, 5, basis points, maximum fee]`.
pub(crate) fn set_transfer_fee_data(transfer_fee_basis_points: u16, maximum_fee: u64) -> [u8; 12] {
    let mut data = [0u8; 12];
    data[0] = 26;
    data[1] = 5;
    data[2..4].copy_from_slice(&transfer_fee_basis_points.to_le_bytes());
    data[4..12].copy_from_slice(&maximum_fee.to_le_bytes());
    data
}

/// `[26, 1, amount, decimals, fee]`.
pub(crate) fn transfer_checked_with_fee_data(params: TransferCheckedWithFeeParams) -> [u8; 19] {
    let TransferCheckedWithFeeParams {
        amount,
        decimals,
        fee,
    } = params;
    let mut data = [0u8; 19];
    data[0] = 26;
    data[1] = 1;
    data[2..10].copy_from_slice(&amount.to_le_bytes());
    data[10] = decimals;
    data[11..19].copy_from_slice(&fee.to_le_bytes());
    data
}

#[inline(never)]
pub(super) fn initialize_transfer_fee_config(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    transfer_fee_config_authority: Option<&Address>,
    withdraw_withheld_authority: Option<&Address>,
    transfer_fee_basis_points: u16,
    maximum_fee: u64,
) -> Result<()> {
    let (data, len) = transfer_fee_setup_data(
        transfer_fee_config_authority,
        withdraw_withheld_authority,
        transfer_fee_basis_points,
        maximum_fee,
    );
    send_as(program, [mint.into()], SETUP, &data[..len], &[])
}

#[inline(never)]
pub(super) fn set_transfer_fee_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    transfer_fee_basis_points: u16,
    maximum_fee: u64,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = set_transfer_fee_data(transfer_fee_basis_points, maximum_fee);
    send_as(
        program,
        [mint.into(), authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

#[inline(never)]
pub(super) fn transfer_checked_with_fee_signed(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    params: TransferCheckedWithFeeParams,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = transfer_checked_with_fee_data(params);
    send_as(
        program,
        [source.into(), mint, destination.into(), authority],
        TRANSFER_CHECKED_ROLES,
        &data,
        signer_seeds,
    )
}

/// Permissionlessly sweeps withheld fees from `sources` into `mint`.
#[inline(never)]
pub(super) fn harvest_withheld_tokens_to_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    sources: &[CpiHandle<'_>],
) -> Result<()> {
    if sources.len() > MAX_TRANSFER_FEE_SOURCE_ACCOUNTS {
        return Err(NaclacError::TooManyExtraAccounts.into());
    }
    let mut accounts = [(CpiHandle::from(mint), Role::Writable); MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 1];
    for (slot, source) in accounts[1..].iter_mut().zip(sources) {
        *slot = (*source, Role::Writable);
    }
    send_counted(program, &accounts, sources.len() + 1, &HARVEST_DATA, &[])
}

#[inline(never)]
pub(super) fn withdraw_withheld_tokens_from_mint_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    send_as(
        program,
        [mint.into(), destination.into(), authority],
        WITHDRAW_FROM_MINT_ROLES,
        &WITHDRAW_FROM_MINT_DATA,
        signer_seeds,
    )
}

/// Withdraws withheld fees directly from `sources`; `mint` is read-only.
#[inline(never)]
pub(super) fn withdraw_withheld_tokens_from_accounts_signed(
    program: CpiHandle<'_>,
    mint: CpiHandle<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    sources: &[CpiHandle<'_>],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    if sources.len() > MAX_TRANSFER_FEE_SOURCE_ACCOUNTS {
        return Err(NaclacError::TooManyExtraAccounts.into());
    }
    let mut accounts = [(mint, Role::Readonly); MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 3];
    accounts[1] = (destination.into(), Role::Writable);
    accounts[2] = (authority, Role::ReadonlySigner);
    for (slot, source) in accounts[3..].iter_mut().zip(sources) {
        *slot = (*source, Role::Writable);
    }
    let data = withdraw_from_accounts_data(sources.len() as u8);
    send_counted(
        program,
        &accounts,
        sources.len() + 3,
        &data,
        signer_seeds,
    )
}
