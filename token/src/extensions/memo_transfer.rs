//! `MemoTransfer` token-account extension and its enable/disable CPIs.
//! `Enable` initializes the extension implicitly if absent.

use {
    super::{
        instruction::{send_as, AUTHORIZED},
        Extension, Token2022Program,
    },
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

pub(crate) const ENABLE_MEMO_TRANSFER: [u8; 2] = [30, 0];
pub(crate) const DISABLE_MEMO_TRANSFER: [u8; 2] = [30, 1];

/// Sends `Enable` or `Disable`, either of which adds the extension if it is absent.
#[inline(never)]
fn set_required_memo_transfers(
    program: CpiHandle<'_>,
    account: CpiHandleMut<'_>,
    owner: CpiHandle<'_>,
    data: &[u8; 2],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    send_as(
        program,
        [account.into(), owner],
        AUTHORIZED,
        data,
        signer_seeds,
    )
}

pub trait MemoTransferCpi: Token2022Program {
    /// Requires memos on inbound transfers, adding the extension if absent.
    fn enable_required_memo_transfers(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
    ) -> Result<()> {
        self.enable_required_memo_transfers_signed(account, owner, &[])
    }

    fn enable_required_memo_transfers_signed(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        set_required_memo_transfers(
            self.token_2022_handle()?,
            account,
            owner,
            &ENABLE_MEMO_TRANSFER,
            signer_seeds,
        )
    }

    /// Stops requiring memos on inbound transfers.
    fn disable_required_memo_transfers(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
    ) -> Result<()> {
        self.disable_required_memo_transfers_signed(account, owner, &[])
    }

    fn disable_required_memo_transfers_signed(
        &self,
        account: CpiHandleMut<'_>,
        owner: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        set_required_memo_transfers(
            self.token_2022_handle()?,
            account,
            owner,
            &DISABLE_MEMO_TRANSFER,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> MemoTransferCpi for P {}
