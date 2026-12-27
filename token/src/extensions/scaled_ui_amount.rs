//! `ScaledUiAmountConfig` mint extension and its initialize/update CPIs.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{read_optional_address, Extension, Token2022Program},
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

/// Wire encoding: `[43, 0]`, 32-byte `authority` (zero = `None`), LE `f64` `multiplier`.
#[inline(never)]
fn initialize_scaled_ui_amount_config(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    multiplier: f64,
) -> Result<()> {
    super::reject_zero_address(authority)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![43u8, 0u8];
        data.extend_from_slice(authority.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));
        data.extend_from_slice(&multiplier.to_le_bytes());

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
        let ix = ::pinocchio_token_2022::instructions::scaled_ui_amount::Initialize {
            mint_account: &mint.info.view,
            authority: authority.map(|a| a.as_address()),
            multiplier,
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Schedules a new UI multiplier at `effective_timestamp` (signed by the multiplier authority).
/// Wire encoding: `[43, 1]`, LE `f64` `multiplier`, LE `i64` `effective_timestamp`.
/// Builds raw `InstructionView` on pinocchio to avoid multisig generics.
fn update_scaled_ui_amount_multiplier(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    multiplier: f64,
    effective_timestamp: i64,
) -> Result<()> {
    update_scaled_ui_amount_multiplier_signed(
        program,
        mint,
        authority,
        multiplier,
        effective_timestamp,
        &[],
    )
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
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![43u8, 1u8];
        data.extend_from_slice(&multiplier.to_le_bytes());
        data.extend_from_slice(&effective_timestamp.to_le_bytes());

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data,
        };
        let accounts = [CpiHandle::from(mint), authority, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = [0u8; 18];
        data[0] = 43;
        data[1] = 1;
        data[2..10].copy_from_slice(&multiplier.to_le_bytes());
        data[10..18].copy_from_slice(&effective_timestamp.to_le_bytes());

        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(mint_handle.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                authority.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &data,
        };
        let handles = [mint_handle, authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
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
        update_scaled_ui_amount_multiplier(
            self.token_2022_handle()?,
            mint,
            authority,
            multiplier,
            effective_timestamp,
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
