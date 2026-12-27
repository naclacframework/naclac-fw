//! `MintCloseAuthority` mint extension and its initialize CPI.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{Extension, Token2022Program},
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

/// `[25, 0 | 1 ++ authority?]`.
#[inline(never)]
fn initialize_mint_close_authority(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    close_authority: Option<&Address>,
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![25u8];
        match close_authority {
            Some(authority) => {
                data.push(1);
                data.extend_from_slice(authority.as_ref());
            }
            None => data.push(0),
        }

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
        let ix = ::pinocchio_token_2022::instructions::mint_close_authority::InitializeMintCloseAuthority {
            mint: &mint.info.view,
            close_authority: close_authority.map(|a| a.as_address()),
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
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
