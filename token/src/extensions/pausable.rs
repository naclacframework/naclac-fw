//! `PausableConfig` (mint) and `PausableAccount` (token-account) extensions, plus
//! `PausableCpi`.

use {
    super::{
        instruction::{send_as, AUTHORIZED, SETUP},
        Extension, Token2022Program,
    },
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

/// `[44, 0, authority]`.
pub(crate) fn pausable_setup_data(authority: &Address) -> [u8; 34] {
    let mut data = [0u8; 34];
    data[0] = 44;
    data[2..34].copy_from_slice(authority.as_ref());
    data
}

pub(crate) const PAUSE_DATA: [u8; 2] = [44, 1];
pub(crate) const RESUME_DATA: [u8; 2] = [44, 2];

#[inline(never)]
fn initialize_pausable_config(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: &Address,
) -> Result<()> {
    let data = pausable_setup_data(authority);
    send_as(program, [mint.into()], SETUP, &data, &[])
}

/// Sends `Pause` or `Resume`, signed by the pause authority.
#[inline(never)]
fn set_paused(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    data: &[u8; 2],
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    send_as(
        program,
        [mint.into(), authority],
        AUTHORIZED,
        data,
        signer_seeds,
    )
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
        self.pause_mint_signed(mint, authority, &[])
    }

    fn pause_mint_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        set_paused(
            self.token_2022_handle()?,
            mint,
            authority,
            &PAUSE_DATA,
            signer_seeds,
        )
    }

    /// Resumes a paused mint, signed by the pause authority.
    fn resume_mint(&self, mint: CpiHandleMut<'_>, authority: CpiHandle<'_>) -> Result<()> {
        self.resume_mint_signed(mint, authority, &[])
    }

    fn resume_mint_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        set_paused(
            self.token_2022_handle()?,
            mint,
            authority,
            &RESUME_DATA,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> PausableCpi for P {}
