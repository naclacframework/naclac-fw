//! `PermissionedBurnConfig` mint extension and its initialize/burn CPIs (`ConfidentialBurn` is
//! out of scope).

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{Extension, Token2022Program},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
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

/// Wire encoding: `[46, 0]` plus non-optional 32-byte `authority`.
#[inline(never)]
fn initialize_permissioned_burn(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: &Address,
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![46u8, 0u8];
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
        let ix = ::pinocchio_token_2022::instructions::permissioned_burn::Initialize {
            mint: &mint.info.view,
            authority: authority.as_address(),
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Burns tokens on a `PermissionedBurnConfig` mint; both `permissioned_burn_authority` and
/// `authority` must sign. Wire encoding: `[46, 1]` plus LE `u64` `amount`.
/// Builds raw `InstructionView` on pinocchio to avoid multisig generics.
fn permissioned_burn(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    mint: CpiHandleMut<'_>,
    permissioned_burn_authority: CpiHandle<'_>,
    authority: CpiHandle<'_>,
    amount: u64,
) -> Result<()> {
    permissioned_burn_signed(
        program,
        source,
        mint,
        permissioned_burn_authority,
        authority,
        amount,
        &[],
    )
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
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![46u8, 1u8];
        data.extend_from_slice(&amount.to_le_bytes());

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(source.info.address(), false),
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(
                    permissioned_burn_authority.info.address(),
                    true,
                ),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data,
        };
        let accounts = [
            CpiHandle::from(source),
            CpiHandle::from(mint),
            permissioned_burn_authority,
            authority,
            program,
        ];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = [0u8; 10];
        data[0] = 46;
        data[1] = 1;
        data[2..10].copy_from_slice(&amount.to_le_bytes());

        let source_handle: CpiHandle<'_> = CpiHandle::from(source);
        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(
                source_handle.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::writable(mint_handle.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                permissioned_burn_authority.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                authority.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &data,
        };
        let handles = [
            source_handle,
            mint_handle,
            permissioned_burn_authority,
            authority,
        ];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

/// Numeric parameters for `permissioned_burn_checked(_signed)` (`[46, 2]`, LE `u64`, `u8`).
#[derive(Copy, Clone, Debug)]
pub struct PermissionedBurnCheckedParams {
    pub amount: u64,
    pub decimals: u8,
}

fn permissioned_burn_checked(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    mint: CpiHandleMut<'_>,
    permissioned_burn_authority: CpiHandle<'_>,
    authority: CpiHandle<'_>,
    amount: u64,
    decimals: u8,
) -> Result<()> {
    permissioned_burn_checked_signed(
        program,
        source,
        mint,
        permissioned_burn_authority,
        authority,
        PermissionedBurnCheckedParams { amount, decimals },
        &[],
    )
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
    let PermissionedBurnCheckedParams { amount, decimals } = params;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![46u8, 2u8];
        data.extend_from_slice(&amount.to_le_bytes());
        data.push(decimals);

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(source.info.address(), false),
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(
                    permissioned_burn_authority.info.address(),
                    true,
                ),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data,
        };
        let accounts = [
            CpiHandle::from(source),
            CpiHandle::from(mint),
            permissioned_burn_authority,
            authority,
            program,
        ];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = [0u8; 11];
        data[0] = 46;
        data[1] = 2;
        data[2..10].copy_from_slice(&amount.to_le_bytes());
        data[10] = decimals;

        let source_handle: CpiHandle<'_> = CpiHandle::from(source);
        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(
                source_handle.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::writable(mint_handle.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                permissioned_burn_authority.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                authority.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &data,
        };
        let handles = [
            source_handle,
            mint_handle,
            permissioned_burn_authority,
            authority,
        ];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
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
        permissioned_burn(
            self.token_2022_handle()?,
            source,
            mint,
            permissioned_burn_authority,
            authority,
            amount,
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
        permissioned_burn_checked(
            self.token_2022_handle()?,
            source,
            mint,
            permissioned_burn_authority,
            authority,
            amount,
            decimals,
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
