//! `MemoTransfer` token-account extension and its enable/disable CPIs.
//! `Enable` initializes the extension implicitly if absent.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{Extension, Token2022Program},
    crate::prelude::{CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 1-byte `MemoTransfer` extension (`require_incoming_transfer_memos: bool`).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct MemoTransfer(pub [u8; 1]);

unsafe impl Pod for MemoTransfer {}
unsafe impl Zeroable for MemoTransfer {}
impl Extension for MemoTransfer {
    const TYPE: u16 = 8; // ExtensionType::MemoTransfer
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

impl MemoTransfer {
    pub fn require_incoming_transfer_memos(&self) -> bool {
        self.0[0] != 0
    }
}

/// Requires memos on inbound transfers (`[30, 0]`), adding the extension if absent.
fn enable_required_memo_transfers(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    owner: CpiHandle<'_>,
) -> Result<()> {
    enable_required_memo_transfers_signed(program, account, owner, &[])
}

#[inline(never)]
fn enable_required_memo_transfers_signed(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    owner: CpiHandle<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(account.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(owner.info.address(), true),
            ],
            data: vec![30u8, 0u8],
        };
        let accounts = [CpiHandle::from(account), owner, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let account_handle: CpiHandle<'_> = CpiHandle::from(account);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(
                account_handle.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                owner.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &[30u8, 0u8],
        };
        let handles = [account_handle, owner];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

/// Stops requiring memos on inbound transfers (`[30, 1]`), adding the extension if absent.
fn disable_required_memo_transfers(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    owner: CpiHandle<'_>,
) -> Result<()> {
    disable_required_memo_transfers_signed(program, account, owner, &[])
}

#[inline(never)]
fn disable_required_memo_transfers_signed(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    owner: CpiHandle<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = solana_instruction::Instruction {
            program_id: program.address(),
            accounts: vec![
                solana_instruction::AccountMeta::new(account.info.address(), false),
                solana_instruction::AccountMeta::new_readonly(owner.info.address(), true),
            ],
            data: vec![30u8, 1u8],
        };
        let accounts = [CpiHandle::from(account), owner, program];
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let account_handle: CpiHandle<'_> = CpiHandle::from(account);
        let ix_accounts = [
            ::pinocchio::instruction::InstructionAccount::writable(
                account_handle.info.view.address(),
            ),
            ::pinocchio::instruction::InstructionAccount::readonly_signer(
                owner.info.view.address(),
            ),
        ];
        let instruction = ::pinocchio::instruction::InstructionView {
            program_id: program.info.view.address(),
            accounts: &ix_accounts,
            data: &[30u8, 1u8],
        };
        let handles = [account_handle, owner];
        crate::cpi::invoke_signed_pinocchio_handles(&instruction, &handles, signer_seeds)
    }
}

pub trait MemoTransferCpi: Token2022Program {
    /// Requires memos on inbound transfers, adding the extension if absent.
    fn enable_required_memo_transfers(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
    ) -> Result<()> {
        enable_required_memo_transfers(self.token_2022_handle()?, account, owner)
    }

    fn enable_required_memo_transfers_signed(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        enable_required_memo_transfers_signed(
            self.token_2022_handle()?,
            account,
            owner,
            signer_seeds,
        )
    }

    /// Stops requiring memos on inbound transfers.
    fn disable_required_memo_transfers(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
    ) -> Result<()> {
        disable_required_memo_transfers(self.token_2022_handle()?, account, owner)
    }

    fn disable_required_memo_transfers_signed(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        disable_required_memo_transfers_signed(
            self.token_2022_handle()?,
            account,
            owner,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> MemoTransferCpi for P {}
