//! `InterestBearingConfig` mint extension and its initialize/update-rate CPIs.

use {
    super::{
        instruction::{optional_address, send_as, AUTHORIZED, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 52-byte `InterestBearingConfig`: `[rate_authority: 32, init_ts: i64, avg_rate: i16,
/// last_update_ts: i64, current_rate: i16]`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct InterestBearingConfig(pub [u8; 52]);

unsafe impl Pod for InterestBearingConfig {}
unsafe impl Zeroable for InterestBearingConfig {}
impl Extension for InterestBearingConfig {
    const TYPE: u16 = 10; // ExtensionType::InterestBearingConfig
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl InterestBearingConfig {
    pub fn rate_authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn initialization_timestamp(&self) -> i64 {
        i64::from_le_bytes(
            self.0[32..40]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        )
    }
    pub fn pre_update_average_rate(&self) -> i16 {
        i16::from_le_bytes(
            self.0[40..42]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        )
    }
    pub fn last_update_timestamp(&self) -> i64 {
        i64::from_le_bytes(
            self.0[42..50]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        )
    }
    pub fn current_rate(&self) -> i16 {
        i16::from_le_bytes(
            self.0[50..52]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        )
    }
}

/// `[33, 0, rate_authority, rate]`.
pub(crate) fn interest_bearing_setup_data(
    rate_authority: Option<&Address>,
    rate: i16,
) -> Result<[u8; 36]> {
    let mut data = [0u8; 36];
    data[0] = 33;
    data[2..34].copy_from_slice(&optional_address(rate_authority)?);
    data[34..36].copy_from_slice(&rate.to_le_bytes());
    Ok(data)
}

/// `[33, 1, rate]`.
pub(crate) fn interest_bearing_rate_data(rate: i16) -> [u8; 4] {
    let rate = rate.to_le_bytes();
    [33, 1, rate[0], rate[1]]
}

#[inline(never)]
fn initialize_interest_bearing_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    rate_authority: Option<&Address>,
    rate: i16,
) -> Result<()> {
    let data = interest_bearing_setup_data(rate_authority, rate)?;
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn update_interest_bearing_mint_rate_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    rate_authority: CpiHandle<'_>,
    rate: i16,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = interest_bearing_rate_data(rate);
    send_as(
        program,
        [mint.into(), rate_authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

pub trait InterestBearingMintCpi: Token2022Program {
    /// Initializes `InterestBearingConfig` on a mint; call before `initialize_mint`.
    fn initialize_interest_bearing_mint(
        &self,
        mint: CpiHandleMut<'_>,
        rate_authority: Option<&Address>,
        rate: i16,
    ) -> Result<()> {
        initialize_interest_bearing_mint(self.token_2022_handle()?, mint, rate_authority, rate)
    }

    /// Changes the interest rate, signed by the rate authority.
    fn update_interest_bearing_mint_rate(
        &self,
        mint: CpiHandleMut<'_>,
        rate_authority: CpiHandle<'_>,
        rate: i16,
    ) -> Result<()> {
        self.update_interest_bearing_mint_rate_signed(mint, rate_authority, rate, &[])
    }

    fn update_interest_bearing_mint_rate_signed(
        &self,
        mint: CpiHandleMut<'_>,
        rate_authority: CpiHandle<'_>,
        rate: i16,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_interest_bearing_mint_rate_signed(
            self.token_2022_handle()?,
            mint,
            rate_authority,
            rate,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> InterestBearingMintCpi for P {}
