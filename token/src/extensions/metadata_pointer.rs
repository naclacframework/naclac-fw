//! `MetadataPointer` mint extension and its initialize/update CPIs.

use {
    super::{
        instruction::{pointer_setup_data, pointer_update_data, send_as, AUTHORIZED, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 64-byte `MetadataPointer` extension: `[authority: 32, metadata_address: 32]`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct MetadataPointer(pub [u8; 64]);

unsafe impl Pod for MetadataPointer {}
unsafe impl Zeroable for MetadataPointer {}
impl Extension for MetadataPointer {
    const TYPE: u16 = 18; // ExtensionType::MetadataPointer
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl MetadataPointer {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn metadata_address(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
}

pub(crate) const METADATA_POINTER: u8 = 39;

#[inline(never)]
fn initialize_metadata_pointer(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    metadata_address: Option<&Address>,
) -> Result<()> {
    let data = pointer_setup_data(METADATA_POINTER, authority, metadata_address)?;
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn update_metadata_pointer_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    metadata_address: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = pointer_update_data(METADATA_POINTER, metadata_address)?;
    send_as(
        program,
        [mint.into(), authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

pub trait MetadataPointerCpi: Token2022Program {
    /// Initializes `MetadataPointer` on a mint; call before `initialize_mint`.
    fn initialize_metadata_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: Option<&Address>,
        metadata_address: Option<&Address>,
    ) -> Result<()> {
        initialize_metadata_pointer(self.token_2022_handle()?, mint, authority, metadata_address)
    }

    /// Changes the metadata address, signed by the pointer authority.
    fn update_metadata_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        metadata_address: Option<&Address>,
    ) -> Result<()> {
        self.update_metadata_pointer_signed(mint, authority, metadata_address, &[])
    }

    fn update_metadata_pointer_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        metadata_address: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_metadata_pointer_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            metadata_address,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> MetadataPointerCpi for P {}
