//! `InterestBearingConfig` mint extension and its initialize/update-rate CPIs.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{read_optional_address, Extension, Token2022Program},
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
#[inline(never)]
fn initialize_interest_bearing_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    rate_authority: Option<&Address>,
    rate: i16,
) -> Result<()> {
    super::reject_zero_address(rate_authority)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![33u8, 0u8];
        data.extend_from_slice(rate_authority.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));
        data.extend_from_slice(&rate.to_le_bytes());

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![solana_instruction::AccountMeta::new(
                mint.info.address(),
                false,
            )],
            data,
        };
        let accounts = [CpiHandle::from(mint), program];
        crate::cpi::invoke_signed(&ix, &accounts, &[])
    }

    #[cfg(feature = "pinocchio")]
    {
        let ix = ::pinocchio_token_2022::instructions::interest_bearing_mint::Initialize {
            mint: &mint.info.view,
            rate_authority: rate_authority.map(|a| a.as_address()),
            rate,
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Updates the interest rate (`[33, 1, rate]`), signed by rate authority.
fn update_interest_bearing_mint_rate(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    rate_authority: CpiHandle<'_>,
    rate: i16,
) -> Result<()> {
    update_interest_bearing_mint_rate_signed(program, mint, rate_authority, rate, &[])
}

#[inline(never)]
fn update_interest_bearing_mint_rate_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    rate_authority: CpiHandle<'_>,
    rate: i16,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![33u8, 1u8];
        data.extend_from_slice(&rate.to_le_bytes());

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(rate_authority.info.address(), true),
            ],
            data,
        };
        let accounts = [CpiHandle::from(mint), rate_authority, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = [0u8; 4];
        data[0] = 33;
        data[1] = 1;
        data[2..4].copy_from_slice(&rate.to_le_bytes());

        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(mint_handle.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                rate_authority.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &data,
        };
        let handles = [mint_handle, rate_authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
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
        update_interest_bearing_mint_rate(self.token_2022_handle()?, mint, rate_authority, rate)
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
