//! `ScaledUiAmountConfig` mint extension and its initialize/update CPIs.

use {
    super::{
        instruction::{optional_address, send_as, AUTHORIZED, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 56-byte `ScaledUiAmountConfig` extension (`authority`, `multiplier`, `new_timestamp`,
/// `new_multiplier`; multipliers are LE `f64`).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct ScaledUiAmountConfig(pub [u8; 56]);

unsafe impl Pod for ScaledUiAmountConfig {}
unsafe impl Zeroable for ScaledUiAmountConfig {}
impl Extension for ScaledUiAmountConfig {
    const TYPE: u16 = 25; // ExtensionType::ScaledUiAmount
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl ScaledUiAmountConfig {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn multiplier(&self) -> f64 {
        f64::from_le_bytes(
            self.0[32..40]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        )
    }
    pub fn new_multiplier_effective_timestamp(&self) -> i64 {
        i64::from_le_bytes(
            self.0[40..48]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        )
    }
    pub fn new_multiplier(&self) -> f64 {
        f64::from_le_bytes(
            self.0[48..56]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        )
    }
}

/// `[43, 0, authority, multiplier]`.
pub(crate) fn scaled_ui_amount_setup_data(
    authority: Option<&Address>,
    multiplier: f64,
) -> Result<[u8; 42]> {
    let mut data = [0u8; 42];
    data[0] = 43;
    data[2..34].copy_from_slice(&optional_address(authority)?);
    data[34..42].copy_from_slice(&multiplier.to_le_bytes());
    Ok(data)
}

/// `[43, 1, multiplier, effective_timestamp]`.
pub(crate) fn scaled_ui_amount_update_data(multiplier: f64, effective_timestamp: i64) -> [u8; 18] {
    let mut data = [0u8; 18];
    data[0] = 43;
    data[1] = 1;
    data[2..10].copy_from_slice(&multiplier.to_le_bytes());
    data[10..18].copy_from_slice(&effective_timestamp.to_le_bytes());
    data
}

#[inline(never)]
fn initialize_scaled_ui_amount_config(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    multiplier: f64,
) -> Result<()> {
    let data = scaled_ui_amount_setup_data(authority, multiplier)?;
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn update_scaled_ui_amount_multiplier_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    multiplier: f64,
    effective_timestamp: i64,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = scaled_ui_amount_update_data(multiplier, effective_timestamp);
    send_as(
        program,
        [mint.into(), authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

pub trait ScaledUiAmountCpi: Token2022Program {
    /// Initializes `ScaledUiAmountConfig` on a mint; call before `initialize_mint`.
    fn initialize_scaled_ui_amount_config(
        &self,
        mint: CpiHandleMut<'_>,
        authority: Option<&Address>,
        multiplier: f64,
    ) -> Result<()> {
        initialize_scaled_ui_amount_config(self.token_2022_handle()?, mint, authority, multiplier)
    }

    /// Schedules a new multiplier at `effective_timestamp`, signed by the multiplier authority.
    fn update_scaled_ui_amount_multiplier(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        multiplier: f64,
        effective_timestamp: i64,
    ) -> Result<()> {
        self.update_scaled_ui_amount_multiplier_signed(
            mint,
            authority,
            multiplier,
            effective_timestamp,
            &[],
        )
    }

    fn update_scaled_ui_amount_multiplier_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        multiplier: f64,
        effective_timestamp: i64,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_scaled_ui_amount_multiplier_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            multiplier,
            effective_timestamp,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> ScaledUiAmountCpi for P {}
