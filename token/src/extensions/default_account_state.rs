//! `DefaultAccountState` mint extension and its initialize/update CPIs.

use {
    super::{
        instruction::{send_as, AUTHORIZED, SETUP},
        Extension, Token2022Program,
    },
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
pub(crate) fn default_account_state_setup_data(state: u8) -> [u8; 3] {
    [28, 0, state]
}

/// `[28, 1, state]`.
pub(crate) fn default_account_state_update_data(state: u8) -> [u8; 3] {
    [28, 1, state]
}

#[inline(never)]
fn initialize_default_account_state(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    state: u8,
) -> Result<()> {
    let data = default_account_state_setup_data(state);
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn update_default_account_state_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    freeze_authority: CpiHandle<'_>,
    state: u8,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = default_account_state_update_data(state);
    send_as(
        program,
        [mint.into(), freeze_authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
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
        self.update_default_account_state_signed(mint, freeze_authority, state, &[])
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
