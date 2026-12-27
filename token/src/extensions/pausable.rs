//! `PausableConfig` (mint) and `PausableAccount` (token-account) extensions, plus
//! `PausableCpi`.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{Extension, Token2022Program},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 33-byte `PausableConfig` extension (`authority: [u8; 32]`, `paused: bool`).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct PausableConfig(pub [u8; 33]);

unsafe impl Pod for PausableConfig {}
unsafe impl Zeroable for PausableConfig {}
impl Extension for PausableConfig {
    const TYPE: u16 = 26; // ExtensionType::Pausable
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl PausableConfig {
    pub fn authority(&self) -> Option<Address> {
        super::read_optional_address(&self.0, 0)
    }
    pub fn paused(&self) -> bool {
        self.0[32] != 0
    }
}

/// Zero-byte marker Token-2022 attaches to accounts of a `PausableConfig` mint.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct PausableAccount;

unsafe impl Pod for PausableAccount {}
unsafe impl Zeroable for PausableAccount {}
impl Extension for PausableAccount {
    const TYPE: u16 = 27; // ExtensionType::PausableAccount
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

/// Wire encoding: `[44, 0]` followed by a non-optional 32-byte `authority`.
#[inline(never)]
fn initialize_pausable_config(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: &Address,
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![44u8, 0u8];
        data.extend_from_slice(authority.as_ref());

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
        let ix = ::pinocchio_token_2022::instructions::pausable::Initialize {
            mint: &mint.info.view,
            authority: authority.as_address(),
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Pauses minting, burning, and transferring on the mint (signed by the pause authority).
/// Wire encoding: `[44, 1]`. Builds raw `InstructionView` on pinocchio to avoid multisig generics.
fn pause_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
) -> Result<()> {
    pause_mint_signed(program, mint, authority, &[])
}

#[inline(never)]
fn pause_mint_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data: vec![44u8, 1u8],
        };
        let accounts = [CpiHandle::from(mint), authority, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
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
            data: &[44u8, 1u8],
        };
        let handles = [mint_handle, authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

/// Resumes minting, burning, and transferring on the mint (signed by the pause authority).
/// Wire encoding: `[44, 2]`.
fn resume_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
) -> Result<()> {
    resume_mint_signed(program, mint, authority, &[])
}

#[inline(never)]
fn resume_mint_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data: vec![44u8, 2u8],
        };
        let accounts = [CpiHandle::from(mint), authority, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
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
            data: &[44u8, 2u8],
        };
        let handles = [mint_handle, authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

pub trait PausableCpi: Token2022Program {
    /// Initializes `PausableConfig` on a mint; call before `initialize_mint`.
    fn initialize_pausable_config(
        &self,
        mint: CpiHandleMut<'_>,
        authority: &Address,
    ) -> Result<()> {
        initialize_pausable_config(self.token_2022_handle()?, mint, authority)
    }

    /// Pauses minting, burning and transferring, signed by the pause authority.
    fn pause_mint(&self, mint: CpiHandleMut<'_>, authority: CpiHandle<'_>) -> Result<()> {
        pause_mint(self.token_2022_handle()?, mint, authority)
    }

    fn pause_mint_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        pause_mint_signed(self.token_2022_handle()?, mint, authority, signer_seeds)
    }

    /// Resumes a paused mint, signed by the pause authority.
    fn resume_mint(&self, mint: CpiHandleMut<'_>, authority: CpiHandle<'_>) -> Result<()> {
        resume_mint(self.token_2022_handle()?, mint, authority)
    }

    fn resume_mint_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        resume_mint_signed(self.token_2022_handle()?, mint, authority, signer_seeds)
    }
}

impl<P: Token2022Program> PausableCpi for P {}
