//! `TransferFeeConfig` (mint) and `TransferFeeAmount` (token-account) extensions and their CPIs.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{
        ceil_div_u128, read_optional_address, read_u16, read_u64, Extension, Token2022Program,
    },
    crate::prelude::{
        Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Pod, Result, Zeroable,
    },
};

/// Raw 108-byte `TransferFeeConfig` mint extension (authorities, withheld fees, older/newer fees).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferFeeConfig(pub [u8; 108]);

unsafe impl Pod for TransferFeeConfig {}
unsafe impl Zeroable for TransferFeeConfig {}
impl Extension for TransferFeeConfig {
    const TYPE: u16 = 1; // ExtensionType::TransferFeeConfig
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl TransferFeeConfig {
    pub fn transfer_fee_config_authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn withdraw_withheld_authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
    /// Withheld transfer fees already moved to the mint, pending withdrawal.
    pub fn withheld_amount(&self) -> u64 {
        read_u64(&self.0, 64)
    }
    pub fn older_transfer_fee_epoch(&self) -> u64 {
        read_u64(&self.0, 72)
    }
    pub fn older_transfer_fee_maximum_fee(&self) -> u64 {
        read_u64(&self.0, 80)
    }
    pub fn older_transfer_fee_basis_points(&self) -> u16 {
        read_u16(&self.0, 88)
    }
    pub fn newer_transfer_fee_epoch(&self) -> u64 {
        read_u64(&self.0, 90)
    }
    pub fn newer_transfer_fee_maximum_fee(&self) -> u64 {
        read_u64(&self.0, 98)
    }
    pub fn newer_transfer_fee_basis_points(&self) -> u16 {
        read_u16(&self.0, 106)
    }

    /// Active `(basis_points, maximum_fee)` at `current_epoch`.
    fn active_rate(&self, current_epoch: u64) -> (u16, u64) {
        if current_epoch >= self.newer_transfer_fee_epoch() {
            (
                self.newer_transfer_fee_basis_points(),
                self.newer_transfer_fee_maximum_fee(),
            )
        } else {
            (
                self.older_transfer_fee_basis_points(),
                self.older_transfer_fee_maximum_fee(),
            )
        }
    }

    /// Fee withheld from `pre_fee_amount` at `current_epoch` (ceiling div, capped at max fee).
    pub fn calculate_fee(&self, current_epoch: u64, pre_fee_amount: u64) -> Option<u64> {
        let (basis_points, maximum_fee) = self.active_rate(current_epoch);
        if basis_points == 0 || pre_fee_amount == 0 {
            return Some(0);
        }
        let numerator = (pre_fee_amount as u128).checked_mul(basis_points as u128)?;
        let raw_fee = ceil_div_u128(numerator, 10_000)?;
        let raw_fee: u64 = raw_fee.try_into().ok()?;
        Some(raw_fee.min(maximum_fee))
    }

    /// Net amount received after subtracting `calculate_fee(current_epoch, pre_fee_amount)`.
    pub fn calculate_post_fee_amount(
        &self,
        current_epoch: u64,
        pre_fee_amount: u64,
    ) -> Option<u64> {
        pre_fee_amount.checked_sub(self.calculate_fee(current_epoch, pre_fee_amount)?)
    }
}

/// Raw 8-byte `TransferFeeAmount` token-account extension (unharvested withheld fees).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferFeeAmount(pub [u8; 8]);

unsafe impl Pod for TransferFeeAmount {}
unsafe impl Zeroable for TransferFeeAmount {}
impl Extension for TransferFeeAmount {
    const TYPE: u16 = 2; // ExtensionType::TransferFeeAmount
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

impl TransferFeeAmount {
    pub fn withheld_amount(&self) -> u64 {
        read_u64(&self.0, 0)
    }
}

/// Wire encoding: `[26, 0]`, two `COption<Pubkey>` (`0` or `1` + 32 bytes), LE `u16`, LE `u64`.
#[inline(never)]
fn initialize_transfer_fee_config(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    transfer_fee_config_authority: Option<&Address>,
    withdraw_withheld_authority: Option<&Address>,
    transfer_fee_basis_points: u16,
    maximum_fee: u64,
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![26u8, 0u8];
        if let Some(authority) = transfer_fee_config_authority {
            data.push(1);
            data.extend_from_slice(authority.as_ref());
        } else {
            data.push(0);
        }
        if let Some(authority) = withdraw_withheld_authority {
            data.push(1);
            data.extend_from_slice(authority.as_ref());
        } else {
            data.push(0);
        }
        data.extend_from_slice(&transfer_fee_basis_points.to_le_bytes());
        data.extend_from_slice(&maximum_fee.to_le_bytes());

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
        let ix = ::pinocchio_token_2022::instructions::transfer_fee::InitializeTransferFeeConfig {
            mint: &mint.info.view,
            transfer_fee_config_authority: transfer_fee_config_authority.map(|a| a.as_address()),
            withdraw_withheld_authority: withdraw_withheld_authority.map(|a| a.as_address()),
            transfer_fee_basis_points,
            maximum_fee,
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}

/// Max source accounts per harvest/withdraw batch (keeps total accounts under the 32-account cap).
pub const MAX_TRANSFER_FEE_SOURCE_ACCOUNTS: usize = 16;

/// Updates a mint's transfer fee rate and cap (signed by `transfer_fee_config_authority`).
/// Wire encoding: `[26, 5]`, LE `u16`, LE `u64`.
/// Ongoing CPIs in this file build raw `InstructionView` on pinocchio to avoid multisig generics.
fn set_transfer_fee(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    transfer_fee_basis_points: u16,
    maximum_fee: u64,
) -> Result<()> {
    set_transfer_fee_signed(
        program,
        mint,
        authority,
        transfer_fee_basis_points,
        maximum_fee,
        &[],
    )
}

#[inline(never)]
fn set_transfer_fee_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    transfer_fee_basis_points: u16,
    maximum_fee: u64,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![26u8, 5u8];
        data.extend_from_slice(&transfer_fee_basis_points.to_le_bytes());
        data.extend_from_slice(&maximum_fee.to_le_bytes());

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
        let mut data = [0u8; 12];
        data[0] = 26;
        data[1] = 5;
        data[2..4].copy_from_slice(&transfer_fee_basis_points.to_le_bytes());
        data[4..12].copy_from_slice(&maximum_fee.to_le_bytes());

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

/// Params for `transfer_checked_with_fee(_signed)` (`[26, 1]`, LE `u64`, `u8`, LE `u64`).
/// `fee` must match `TransferFeeConfig::calculate_fee` (or `0` for mints without transfer fees).
#[derive(Copy, Clone, Debug)]
pub struct TransferCheckedWithFeeParams {
    pub amount: u64,
    pub decimals: u8,
    pub fee: u64,
}

fn transfer_checked_with_fee(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    params: TransferCheckedWithFeeParams,
) -> Result<()> {
    transfer_checked_with_fee_signed(program, source, mint, destination, authority, params, &[])
}

#[inline(never)]
fn transfer_checked_with_fee_signed(
    program: CpiHandle<'_>,
    source: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    params: TransferCheckedWithFeeParams,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let TransferCheckedWithFeeParams {
        amount,
        decimals,
        fee,
    } = params;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![26u8, 1u8];
        data.extend_from_slice(&amount.to_le_bytes());
        data.push(decimals);
        data.extend_from_slice(&fee.to_le_bytes());

        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(source.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(mint.info.address(), false),
                solana_instruction::AccountMeta::new(destination.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data,
        };
        let accounts = [
            CpiHandle::from(source),
            mint,
            CpiHandle::from(destination),
            authority,
            program,
        ];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mut data = [0u8; 19];
        data[0] = 26;
        data[1] = 1;
        data[2..10].copy_from_slice(&amount.to_le_bytes());
        data[10] = decimals;
        data[11..19].copy_from_slice(&fee.to_le_bytes());

        let source_handle: CpiHandle<'_> = CpiHandle::from(source);
        let destination_handle: CpiHandle<'_> = CpiHandle::from(destination);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(
                source_handle.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::readonly(mint.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::writable(
                destination_handle.info.view.address(),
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
        let handles = [source_handle, mint, destination_handle, authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

/// Permissionlessly sweeps withheld fees from `sources` into `mint`. Wire encoding: `[26, 4]`.
#[inline(never)]
fn harvest_withheld_tokens_to_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    sources: &[CpiHandle<'_>],
) -> Result<()> {
    if sources.len() > MAX_TRANSFER_FEE_SOURCE_ACCOUNTS {
        return Err(NaclacError::TooManyExtraAccounts.into());
    }
    let data = [26u8, 4u8];

    #[cfg(not(feature = "pinocchio"))]
    {
        let mut accounts = vec![solana_instruction::AccountMeta::new(
            mint.info.address(),
            false,
        )];
        accounts.extend(
            sources
                .iter()
                .map(|source| solana_instruction::AccountMeta::new(source.address(), false)),
        );
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts,
            data: data.to_vec(),
        };
        let mut handles = crate::prelude::Vec::with_capacity(2 + sources.len());
        handles.push(CpiHandle::from(mint));
        handles.extend(sources.iter().cloned());
        handles.push(program);
        crate::cpi::invoke_signed(&ix, &handles, &[])
    }

    #[cfg(feature = "pinocchio")]
    {
        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let mut addresses: [&::pinocchio::Address; MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 1] =
            [mint_handle.info.view.address(); MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 1];
        for (slot, source) in addresses[1..].iter_mut().zip(sources.iter()) {
            *slot = source.info.view.address();
        }
        let ix_accounts_all: [::pinocchio::instruction::InstructionAccount;
            MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 1] = core::array::from_fn(|i| {
            ::pinocchio::instruction::InstructionAccount::writable(addresses[i])
        });
        let ix_accounts = &ix_accounts_all[..sources.len() + 1];

        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: ix_accounts,
            data: &data,
        };
        let mut cpi_handles = [mint_handle; MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 1];
        cpi_handles[1..1 + sources.len()].clone_from_slice(sources);
        crate::cpi::invoke_signed_pinocchio_handles(
            &instruction,
            &cpi_handles[..sources.len() + 1],
            &[],
        )
    }
}

/// Withdraws withheld fees from `mint` (signed by `withdraw_withheld_authority`).
/// Wire encoding: `[26, 2]`.
fn withdraw_withheld_tokens_from_mint(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
) -> Result<()> {
    withdraw_withheld_tokens_from_mint_signed(program, mint, destination, authority, &[])
}

#[inline(never)]
fn withdraw_withheld_tokens_from_mint_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(mint.info.address(), false),
                solana_instruction::AccountMeta::new(destination.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
            ],
            data: vec![26u8, 2u8],
        };
        let accounts = [
            CpiHandle::from(mint),
            CpiHandle::from(destination),
            authority,
            program,
        ];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let mint_handle: CpiHandle<'_> = CpiHandle::from(mint);
        let destination_handle: CpiHandle<'_> = CpiHandle::from(destination);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(mint_handle.info.view.address()),
            ::pinocchio::instruction::InstructionAccount::writable(
                destination_handle.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                authority.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &[26u8, 2u8],
        };
        let handles = [mint_handle, destination_handle, authority];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

/// Withdraws withheld fees directly from `sources` (`mint` is read-only; signed by
/// `withdraw_withheld_authority`). Wire encoding: `[26, 3]`, `num_token_accounts: u8`.
fn withdraw_withheld_tokens_from_accounts(
    program: CpiHandle<'_>,
    mint: CpiHandle<'_>,
    destination: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    sources: &[CpiHandle<'_>],
) -> Result<()> {
    withdraw_withheld_tokens_from_accounts_signed(
        program,
        mint,
        destination,
        authority,
        sources,
        &[],
    )
}

#[inline(never)]
fn withdraw_withheld_tokens_from_accounts_signed(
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
    let num_token_accounts = sources.len() as u8;

    #[cfg(not(feature = "pinocchio"))]
    {
        let mut accounts = vec![
            solana_instruction::AccountMeta::new_readonly(mint.info.address(), false),
            solana_instruction::AccountMeta::new(destination.info.address(), false),
            solana_instruction::AccountMeta::new_readonly(authority.info.address(), true),
        ];
        accounts.extend(
            sources
                .iter()
                .map(|source| solana_instruction::AccountMeta::new(source.address(), false)),
        );
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts,
            data: vec![26u8, 3u8, num_token_accounts],
        };
        let mut handles = crate::prelude::Vec::with_capacity(4 + sources.len());
        handles.push(mint);
        handles.push(CpiHandle::from(destination));
        handles.push(authority);
        handles.extend(sources.iter().cloned());
        handles.push(program);
        crate::cpi::invoke_signed(&ix, &handles, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let destination_handle: CpiHandle<'_> = CpiHandle::from(destination);
        let mut addresses: [&::pinocchio::Address; MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 3] =
            [mint.info.view.address(); MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 3];
        addresses[1] = destination_handle.info.view.address();
        addresses[2] = authority.info.view.address();
        for (slot, source) in addresses[3..].iter_mut().zip(sources.iter()) {
            *slot = source.info.view.address();
        }

        let mut ix_accounts_all: [::pinocchio::instruction::InstructionAccount;
            MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 3] = core::array::from_fn(|i| {
            ::pinocchio::instruction::InstructionAccount::writable(addresses[i])
        });
        ix_accounts_all[0] = ::pinocchio::instruction::InstructionAccount::readonly(addresses[0]);
        ix_accounts_all[2] =
            ::pinocchio::instruction::InstructionAccount::readonly_signer(addresses[2]);
        let ix_accounts = &ix_accounts_all[..sources.len() + 3];

        let data = [26u8, 3u8, num_token_accounts];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: ix_accounts,
            data: &data,
        };
        let mut cpi_handles: [CpiHandle<'_>; MAX_TRANSFER_FEE_SOURCE_ACCOUNTS + 3] =
            core::array::from_fn(|_| mint);
        cpi_handles[1] = destination_handle;
        cpi_handles[2] = authority;
        cpi_handles[3..3 + sources.len()].clone_from_slice(sources);
        crate::cpi::invoke_signed_pinocchio_handles(
            &instruction,
            &cpi_handles[..sources.len() + 3],
            signer_seeds,
        )
    }
}

pub trait TransferFeeCpi: Token2022Program {
    /// Initializes `TransferFeeConfig` on a mint; call before `initialize_mint`.
    fn initialize_transfer_fee_config(
        &self,
        mint: CpiHandleMut<'_>,
        transfer_fee_config_authority: Option<&Address>,
        withdraw_withheld_authority: Option<&Address>,
        transfer_fee_basis_points: u16,
        maximum_fee: u64,
    ) -> Result<()> {
        initialize_transfer_fee_config(
            self.token_2022_handle()?,
            mint,
            transfer_fee_config_authority,
            withdraw_withheld_authority,
            transfer_fee_basis_points,
            maximum_fee,
        )
    }

    /// Changes the fee rate and cap, signed by the fee config authority.
    fn set_transfer_fee(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        transfer_fee_basis_points: u16,
        maximum_fee: u64,
    ) -> Result<()> {
        set_transfer_fee(
            self.token_2022_handle()?,
            mint,
            authority,
            transfer_fee_basis_points,
            maximum_fee,
        )
    }

    fn set_transfer_fee_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        transfer_fee_basis_points: u16,
        maximum_fee: u64,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        set_transfer_fee_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            transfer_fee_basis_points,
            maximum_fee,
            signer_seeds,
        )
    }

    /// `transfer_checked` that states the fee the sender expects to pay.
    fn transfer_checked_with_fee(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        params: TransferCheckedWithFeeParams,
    ) -> Result<()> {
        transfer_checked_with_fee(
            self.token_2022_handle()?,
            source,
            mint,
            destination,
            authority,
            params,
        )
    }

    fn transfer_checked_with_fee_signed(
        &self,
        source: CpiHandleMut<'_>,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        params: TransferCheckedWithFeeParams,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        transfer_checked_with_fee_signed(
            self.token_2022_handle()?,
            source,
            mint,
            destination,
            authority,
            params,
            signer_seeds,
        )
    }

    /// Sweeps withheld fees from `sources` into `mint`; no signature is needed.
    fn harvest_withheld_tokens_to_mint(
        &self,
        mint: CpiHandleMut<'_>,
        sources: &[CpiHandle<'_>],
    ) -> Result<()> {
        harvest_withheld_tokens_to_mint(self.token_2022_handle()?, mint, sources)
    }

    /// Moves the fees held on `mint` to `destination`, signed by the withdraw authority.
    fn withdraw_withheld_tokens_from_mint(
        &self,
        mint: CpiHandleMut<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
    ) -> Result<()> {
        withdraw_withheld_tokens_from_mint(self.token_2022_handle()?, mint, destination, authority)
    }

    fn withdraw_withheld_tokens_from_mint_signed(
        &self,
        mint: CpiHandleMut<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        withdraw_withheld_tokens_from_mint_signed(
            self.token_2022_handle()?,
            mint,
            destination,
            authority,
            signer_seeds,
        )
    }

    /// Moves the fees held on `sources` to `destination`, signed by the withdraw authority.
    fn withdraw_withheld_tokens_from_accounts(
        &self,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        sources: &[CpiHandle<'_>],
    ) -> Result<()> {
        withdraw_withheld_tokens_from_accounts(
            self.token_2022_handle()?,
            mint,
            destination,
            authority,
            sources,
        )
    }

    fn withdraw_withheld_tokens_from_accounts_signed(
        &self,
        mint: CpiHandle<'_>,
        destination: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        sources: &[CpiHandle<'_>],
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        withdraw_withheld_tokens_from_accounts_signed(
            self.token_2022_handle()?,
            mint,
            destination,
            authority,
            sources,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> TransferFeeCpi for P {}

#[cfg(kani)]
#[path = "../../kani/extensions/transfer_fee.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../../tests/unit/extensions/transfer_fee.rs"]
mod tests;
