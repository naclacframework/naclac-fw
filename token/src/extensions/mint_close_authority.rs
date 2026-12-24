//! `MintCloseAuthority` mint extension and its initialize CPI.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::Extension,
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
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

/// Initializes `MintCloseAuthority` (`[25, 0 | 1 ++ authority?]`) before `initialize_mint`.
pub fn initialize_mint_close_authority(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    close_authority: Option<&Address>,
) -> Result<()> {
    initialize_mint_close_authority_signed(program, mint, close_authority, &[])
}

#[inline(never)]
pub fn initialize_mint_close_authority_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    close_authority: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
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
        crate::cpi::invoke_signed(&ix, &accounts, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        let _ = signer_seeds;
        let ix = ::pinocchio_token_2022::instructions::mint_close_authority::InitializeMintCloseAuthority {
            mint: &mint.info.view,
            close_authority: close_authority.map(|a| a.as_address()),
            token_program: program.info.view.address(),
        };
        ix.invoke()
    }
}
