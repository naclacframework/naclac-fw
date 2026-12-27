//! `MintCloseAuthority` mint extension and its initialize CPI.

use {
    super::{
        instruction::{send_as, SETUP},
        Extension, Token2022Program,
    },
    crate::prelude::{Address, CpiHandle, CpiHandleMut, Pod, Result, Zeroable},
};

/// Raw 32-byte `MintCloseAuthority` extension (all-zero means `None`).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct MintCloseAuthority(pub [u8; 32]);

unsafe impl Pod for MintCloseAuthority {}
unsafe impl Zeroable for MintCloseAuthority {}
impl Extension for MintCloseAuthority {
    const TYPE: u16 = 3; // ExtensionType::MintCloseAuthority
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl MintCloseAuthority {
    pub fn close_authority(&self) -> Option<Address> {
        super::read_optional_address(&self.0, 0)
    }
}

/// `[25, 0]`, or `[25, 1, authority]`, with the number of bytes used.
pub(crate) fn mint_close_authority_data(close_authority: Option<&Address>) -> ([u8; 34], usize) {
    let mut data = [0u8; 34];
    data[0] = 25;
    let Some(authority) = close_authority else {
        return (data, 2);
    };
    data[1] = 1;
    data[2..34].copy_from_slice(authority.as_ref());
    (data, 34)
}

#[inline(never)]
fn initialize_mint_close_authority(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    close_authority: Option<&Address>,
) -> Result<()> {
    let (data, len) = mint_close_authority_data(close_authority);
    send_as(program, [mint.into()], SETUP, &data[..len], &[])
}

pub trait MintCloseAuthorityCpi: Token2022Program {
    /// Initializes `MintCloseAuthority`; call before `initialize_mint`.
    fn initialize_mint_close_authority(
        &self,
        mint: CpiHandleMut<'_>,
        close_authority: Option<&Address>,
    ) -> Result<()> {
        initialize_mint_close_authority(self.token_2022_handle()?, mint, close_authority)
    }
}

impl<P: Token2022Program> MintCloseAuthorityCpi for P {}
