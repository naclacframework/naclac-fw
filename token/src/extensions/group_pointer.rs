//! `GroupPointer` mint extension and its initialize/update CPIs.

use {
    super::{
        instruction::{pointer_setup_data, pointer_update_data, send_as, AUTHORIZED, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 64-byte `GroupPointer` extension: `[authority: 32, group_address: 32]`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct GroupPointer(pub [u8; 64]);

unsafe impl Pod for GroupPointer {}
unsafe impl Zeroable for GroupPointer {}
impl Extension for GroupPointer {
    const TYPE: u16 = 20; // ExtensionType::GroupPointer
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl GroupPointer {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn group_address(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
}

pub(crate) const GROUP_POINTER: u8 = 40;

#[inline(never)]
fn initialize_group_pointer(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    group_address: Option<&Address>,
) -> Result<()> {
    let data = pointer_setup_data(GROUP_POINTER, authority, group_address)?;
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn update_group_pointer_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    group_address: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = pointer_update_data(GROUP_POINTER, group_address)?;
    send_as(
        program,
        [mint.into(), authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

pub trait GroupPointerCpi: Token2022Program {
    /// Initializes `GroupPointer` on a mint; call before `initialize_mint`.
    fn initialize_group_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: Option<&Address>,
        group_address: Option<&Address>,
    ) -> Result<()> {
        initialize_group_pointer(self.token_2022_handle()?, mint, authority, group_address)
    }

    /// Changes the group address, signed by the pointer authority.
    fn update_group_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        group_address: Option<&Address>,
    ) -> Result<()> {
        self.update_group_pointer_signed(mint, authority, group_address, &[])
    }

    fn update_group_pointer_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        group_address: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_group_pointer_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            group_address,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> GroupPointerCpi for P {}
