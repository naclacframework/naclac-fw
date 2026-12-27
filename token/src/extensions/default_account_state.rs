//! `DefaultAccountState` mint extension and its initialize/update CPIs.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{Extension, Token2022Program},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 1-byte `DefaultAccountState` extension (`AccountState` for new token accounts).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct DefaultAccountState(pub [u8; 1]);

unsafe impl Pod for DefaultAccountState {}
unsafe impl Zeroable for DefaultAccountState {}
impl Extension for DefaultAccountState {
    const TYPE: u16 = 6; // ExtensionType::DefaultAccountState
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl DefaultAccountState {
    /// Raw SPL `AccountState` byte: `0` = uninitialized, `1` = initialized, `2` = frozen.
    pub fn state(&self) -> u8 {
        self.0[0]
    }
}

/// `[28, 0, state]`.
#[inline(never)]
fn initialize_default_account_state(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    state: u8,
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let data = vec![28u8, 0u8, state];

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
        let data = [28u8, 0u8, state];

        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let ix_accounts = [::pinocchio::instruction::InstructionAccount::writable(
            mint_handle.info.view.address(),
        )];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &data,
        };
        let handles = [mint_handle];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, &[])
    }
}

/// Updates the default account state (discriminant `[28, 1, state]`), signed by freeze authority.
fn update_default_account_state(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    freeze_authority: CpiHandle<'_>,
    state: u8,
) -> Result<()> {
    update_default_account_state_signed(program, mint, freeze_authority, state, &[])
}

#[inline(never)]
fn update_default_account_state_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    freeze_authority: CpiHandle<'_>,
    state: u8,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let data = vec![28u8, 1u8, state];

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(
                    freeze_authority.info.address(),
                    true,
                ),
            ],
            data,
        };
        let accounts = [CpiHandle::from(mint), freeze_authority, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let data = [28u8, 1u8, state];

        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(mint_handle.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                freeze_authority.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &data,
        };
        let handles = [mint_handle, freeze_authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

pub trait DefaultAccountStateCpi: Token2022Program {
    /// Initializes `DefaultAccountState` on a mint; call before `initialize_mint`.
    fn initialize_default_account_state(&self, mint: CpiHandleMut<'_>, state: u8) -> Result<()> {
        initialize_default_account_state(self.token_2022_handle()?, mint, state)
    }

    /// Changes the default account state, signed by the freeze authority.
    fn update_default_account_state(
        &self,
        mint: CpiHandleMut<'_>,
        freeze_authority: CpiHandle<'_>,
        state: u8,
    ) -> Result<()> {
        update_default_account_state(self.token_2022_handle()?, mint, freeze_authority, state)
    }

    fn update_default_account_state_signed(
        &self,
        mint: CpiHandleMut<'_>,
        freeze_authority: CpiHandle<'_>,
        state: u8,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_default_account_state_signed(
            self.token_2022_handle()?,
            mint,
            freeze_authority,
            state,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> DefaultAccountStateCpi for P {}
