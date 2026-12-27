//! `TransferHook` (mint) and `TransferHookAccount` (token-account) extensions and their CPIs
//! (`transfer_checked_with_hook` is `solana`-backend only).

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::{vec, Vec};
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{read_optional_address, Extension, Token2022Program},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 64-byte `TransferHook` mint extension (`authority`, `program_id`).
/// Reading this does not resolve extra hook accounts; use `transfer_checked_with_hook` for CPIs.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferHook(pub [u8; 64]);

unsafe impl Pod for TransferHook {}
unsafe impl Zeroable for TransferHook {}
impl Extension for TransferHook {
    const TYPE: u16 = 14; // ExtensionType::TransferHook
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl TransferHook {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn program_id(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
}

/// Raw 1-byte `TransferHookAccount` extension (Token-2022 sets `transferring` during hook CPIs).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferHookAccount(pub [u8; 1]);

unsafe impl Pod for TransferHookAccount {}
unsafe impl Zeroable for TransferHookAccount {}
impl Extension for TransferHookAccount {
    const TYPE: u16 = 15; // ExtensionType::TransferHookAccount
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

impl TransferHookAccount {
    pub fn transferring(&self) -> bool {
        self.0[0] != 0
    }
}

/// Wire encoding: `[36, 0]`, two 32-byte addresses (all-zero = `None`).
#[inline(never)]
fn initialize_transfer_hook(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    hook_program_id: Option<&Address>,
) -> Result<()> {
    super::reject_zero_address(authority)?;
    super::reject_zero_address(hook_program_id)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![36u8, 0u8];
        data.extend_from_slice(authority.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));
        data.extend_from_slice(hook_program_id.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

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
        let ix = ::pinocchio_token_2022::instructions::transfer_hook::InitializeTransferHook {
            mint: &mint.info.view,
            authority: authority.map(|a| a.as_address()),
            program_id: hook_program_id.map(|a| a.as_address()),
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Updates a mint's hook program (signed by the transfer-hook authority).
/// Wire encoding: `[36, 1]`, 32-byte `hook_program_id` (all-zero = `None`).
/// Builds raw `InstructionView` on pinocchio to avoid multisig generics.
fn transfer_hook_update(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    hook_program_id: Option<&Address>,
) -> Result<()> {
    transfer_hook_update_signed(program, mint, authority, hook_program_id, &[])
}

#[inline(never)]
fn transfer_hook_update_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    hook_program_id: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::reject_zero_address(hook_program_id)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![36u8, 1u8];
        data.extend_from_slice(hook_program_id.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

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
        let mut data = [0u8; 34];
        data[0] = 36;
        data[1] = 1;
        data[2..34].copy_from_slice(hook_program_id.map(|a| a.as_ref()).unwrap_or(&[0u8; 32]));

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

/// Accounts for `transfer_checked_with_hook(_signed)` (`solana` backend only;
/// `spl-transfer-hook-interface` requires `solana_account_info::AccountInfo`).
/// `extra_accounts` must include the hook program, `ExtraAccountMetaList` PDA, and seed accounts.
#[cfg(not(feature = "pinocchio"))]
pub struct TransferCheckedWithHookAccounts<'a, 'b> {
    pub from: CpiHandleMut<'b>,
    pub mint: CpiHandle<'b>,
    pub to: CpiHandleMut<'b>,
    pub authority: CpiHandle<'b>,
    pub hook_program: CpiHandle<'b>,
    pub extra_accounts: &'a [CpiHandle<'b>],
}

#[cfg(not(feature = "pinocchio"))]
fn transfer_checked_with_hook(
    program: CpiHandle<'_>,
    accounts: TransferCheckedWithHookAccounts<'_, '_>,
    amount: u64,
    decimals: u8,
) -> Result<()> {
    transfer_checked_with_hook_signed(program, accounts, amount, decimals, &[])
}

#[cfg(not(feature = "pinocchio"))]
#[inline(never)]
fn transfer_checked_with_hook_signed(
    program: CpiHandle<'_>,
    accounts: TransferCheckedWithHookAccounts<'_, '_>,
    amount: u64,
    decimals: u8,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let mut cpi_instruction = ::spl_token_2022::instruction::transfer_checked(
        &program.address(),
        &accounts.from.info.address(),
        &accounts.mint.info.address(),
        &accounts.to.info.address(),
        &accounts.authority.info.address(),
        &[],
        amount,
        decimals,
    )?;

    let mut handles = vec![
        accounts.from.as_handle(),
        accounts.mint,
        accounts.to.as_handle(),
        accounts.authority,
    ];
    handles.extend_from_slice(accounts.extra_accounts);

    // SAFETY: the infos live only for this call, while the handles keep the accounts borrowed.
    let infos: Vec<_> = handles
        .iter()
        .map(|handle| unsafe { handle.to_readable_info() })
        .collect();
    let (transfer_infos, additional_infos) = infos.split_at(4);

    ::spl_transfer_hook_interface::onchain::add_extra_accounts_for_execute_cpi(
        &mut cpi_instruction,
        &mut transfer_infos.to_vec(),
        &accounts.hook_program.address(),
        transfer_infos[0].clone(),
        transfer_infos[1].clone(),
        transfer_infos[2].clone(),
        transfer_infos[3].clone(),
        amount,
        additional_infos,
    )?;

    crate::cpi::invoke_signed(&cpi_instruction, &handles, signer_seeds)
}

pub trait TransferHookCpi: Token2022Program {
    /// Initializes `TransferHook` on a mint; call before `initialize_mint`.
    fn initialize_transfer_hook(
        &self,
        mint: CpiHandleMut<'_>,
        authority: Option<&Address>,
        hook_program_id: Option<&Address>,
    ) -> Result<()> {
        initialize_transfer_hook(self.token_2022_handle()?, mint, authority, hook_program_id)
    }

    /// Changes the mint's hook program, signed by the transfer-hook authority.
    fn transfer_hook_update(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        hook_program_id: Option<&Address>,
    ) -> Result<()> {
        transfer_hook_update(self.token_2022_handle()?, mint, authority, hook_program_id)
    }

    fn transfer_hook_update_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        hook_program_id: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        transfer_hook_update_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            hook_program_id,
            signer_seeds,
        )
    }

    /// `transfer_checked` for a mint with a hook, forwarding the accounts the hook needs.
    #[cfg(not(feature = "pinocchio"))]
    fn transfer_checked_with_hook(
        &self,
        accounts: TransferCheckedWithHookAccounts<'_, '_>,
        amount: u64,
        decimals: u8,
    ) -> Result<()> {
        transfer_checked_with_hook(self.token_2022_handle()?, accounts, amount, decimals)
    }

    #[cfg(not(feature = "pinocchio"))]
    fn transfer_checked_with_hook_signed(
        &self,
        accounts: TransferCheckedWithHookAccounts<'_, '_>,
        amount: u64,
        decimals: u8,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        transfer_checked_with_hook_signed(
            self.token_2022_handle()?,
            accounts,
            amount,
            decimals,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> TransferHookCpi for P {}
