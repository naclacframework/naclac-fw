//! `NonTransferable` (mint) and `NonTransferableAccount` (token-account) zero-byte markers, plus
//! the mint's initialize CPI. Token-2022 attaches `NonTransferableAccount` automatically.

use {
    super::{
        instruction::{send_as, SETUP},
        Extension, Token2022Program,
    },
    crate::prelude::{CpiHandle, CpiHandleMut, Pod, Result, Zeroable},
};

/// Zero-byte `NonTransferable` mint marker (tokens can only be minted or burned).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct NonTransferable;

unsafe impl Pod for NonTransferable {}
unsafe impl Zeroable for NonTransferable {}
impl Extension for NonTransferable {
    const TYPE: u16 = 9; // ExtensionType::NonTransferable
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

/// Zero-byte `NonTransferableAccount` marker attached to accounts of a `NonTransferable` mint.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct NonTransferableAccount;

unsafe impl Pod for NonTransferableAccount {}
unsafe impl Zeroable for NonTransferableAccount {}
impl Extension for NonTransferableAccount {
    const TYPE: u16 = 13; // ExtensionType::NonTransferableAccount
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

/// `InitializeNonTransferableMint`, which has no payload.
pub(crate) const NON_TRANSFERABLE_DATA: [u8; 1] = [32];

#[inline(never)]
fn initialize_non_transferable_mint(program: CpiHandle<'_>, mint: CpiHandleMut<'_>) -> Result<()> {
    send_as(program, [mint.into()], SETUP, &NON_TRANSFERABLE_DATA, &[])
}

pub trait NonTransferableCpi: Token2022Program {
    /// Initializes `NonTransferable` on a mint; call before `initialize_mint`.
    fn initialize_non_transferable_mint(&self, mint: CpiHandleMut<'_>) -> Result<()> {
        initialize_non_transferable_mint(self.token_2022_handle()?, mint)
    }
}

impl<P: Token2022Program> NonTransferableCpi for P {}
