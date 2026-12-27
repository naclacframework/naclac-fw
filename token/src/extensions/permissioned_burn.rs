//! `PermissionedBurnConfig` mint extension and its initialize/burn CPIs (`ConfidentialBurn` is
//! out of scope).

use {
    super::{
        instruction::{send_as, SETUP},
        Extension, Token2022Program,
    },
    crate::{
        prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
        token::invoke::Role,
    },
};

/// Raw 32-byte `PermissionedBurnConfig` extension (authority required to co-sign burns).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct PermissionedBurnConfig(pub [u8; 32]);

unsafe impl Pod for PermissionedBurnConfig {}
unsafe impl Zeroable for PermissionedBurnConfig {}
impl Extension for PermissionedBurnConfig {
    const TYPE: u16 = 28; // ExtensionType::PermissionedBurn
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl PermissionedBurnConfig {
    pub fn authority(&self) -> Option<Address> {
        super::read_optional_address(&self.0, 0)
    }
}

/// The roles of `[source, mint, permissioned burn authority, authority]`.
pub(crate) const PERMISSIONED_BURN_ROLES: [Role; 4] = [
    Role::Writable,
    Role::Writable,
    Role::ReadonlySigner,
    Role::ReadonlySigner,
];

/// `[46, 0, authority]`.
pub(crate) fn permissioned_burn_setup_data(authority: &Address) -> [u8; 34] {
    let mut data = [0u8; 34];
    data[0] = 46;
    data[2..34].copy_from_slice(authority.as_ref());
    data
}

/// `[46, 1, amount]`.
pub(crate) fn permissioned_burn_data(amount: u64) -> [u8; 10] {
    let mut data = [0u8; 10];
    data[0] = 46;
    data[1] = 1;
    data[2..10].copy_from_slice(&amount.to_le_bytes());
    data
}

/// `[46, 2, amount, decimals]`.
pub(crate) fn permissioned_burn_checked_data(params: PermissionedBurnCheckedParams) -> [u8; 11] {
    let PermissionedBurnCheckedParams { amount, decimals } = params;
    let mut data = [0u8; 11];
    data[0] = 46;
    data[1] = 2;
    data[2..10].copy_from_slice(&amount.to_le_bytes());
    data[10] = decimals;
    data
}

#[inline(never)]
fn initialize_permissioned_burn(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: &Address,
) -> Result<()> {
    let data = permissioned_burn_setup_data(authority);
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn permissioned_burn_signed(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    mint: CpiHandleMut<'_>,
    permissioned_burn_authority: CpiHandle<'_>,
    authority: CpiHandle<'_>,
    amount: u64,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = permissioned_burn_data(amount);
    send_as(
        program,
        [
            source.into(),
            mint.into(),
            permissioned_burn_authority,
            authority,
        ],
        PERMISSIONED_BURN_ROLES,
        &data,
        signer_seeds,
    )
}

/// Numeric parameters for `permissioned_burn_checked(_signed)`.
#[derive(Copy, Clone, Debug)]
pub struct PermissionedBurnCheckedParams {
    pub amount: u64,
    pub decimals: u8,
}

#[inline(never)]
fn permissioned_burn_checked_signed(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    mint: CpiHandleMut<'_>,
    permissioned_burn_authority: CpiHandle<'_>,
    authority: CpiHandle<'_>,
    params: PermissionedBurnCheckedParams,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = permissioned_burn_checked_data(params);
    send_as(
        program,
        [
            source.into(),
            mint.into(),
            permissioned_burn_authority,
            authority,
        ],
        PERMISSIONED_BURN_ROLES,
        &data,
        signer_seeds,
    )
}

pub trait PermissionedBurnCpi: Token2022Program {
    /// Initializes `PermissionedBurnConfig` on a mint; call before `initialize_mint`.
    fn initialize_permissioned_burn(
        &self,
        mint: CpiHandleMut<'_>,
        authority: &Address,
    ) -> Result<()> {
        initialize_permissioned_burn(self.token_2022_handle()?, mint, authority)
    }

    /// Burns on a `PermissionedBurnConfig` mint; both authorities must sign.
    fn permissioned_burn(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandleMut<'_>,
        permissioned_burn_authority: CpiHandle<'_>,
        authority: CpiHandle<'_>,
        amount: u64,
    ) -> Result<()> {
        self.permissioned_burn_signed(
            source,
            mint,
            permissioned_burn_authority,
            authority,
            amount,
            &[],
        )
    }

    fn permissioned_burn_signed(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandleMut<'_>,
        permissioned_burn_authority: CpiHandle<'_>,
        authority: CpiHandle<'_>,
        amount: u64,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        permissioned_burn_signed(
            self.token_2022_handle()?,
            source,
            mint,
            permissioned_burn_authority,
            authority,
            amount,
            signer_seeds,
        )
    }

    /// `permissioned_burn` that also checks the mint's decimals.
    fn permissioned_burn_checked(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandleMut<'_>,
        permissioned_burn_authority: CpiHandle<'_>,
        authority: CpiHandle<'_>,
        amount: u64,
        decimals: u8,
    ) -> Result<()> {
        self.permissioned_burn_checked_signed(
            source,
            mint,
            permissioned_burn_authority,
            authority,
            PermissionedBurnCheckedParams { amount, decimals },
            &[],
        )
    }

    fn permissioned_burn_checked_signed(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandleMut<'_>,
        permissioned_burn_authority: CpiHandle<'_>,
        authority: CpiHandle<'_>,
        params: PermissionedBurnCheckedParams,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        permissioned_burn_checked_signed(
            self.token_2022_handle()?,
            source,
            mint,
            permissioned_burn_authority,
            authority,
            params,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> PermissionedBurnCpi for P {}
