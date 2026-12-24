//! `PermanentDelegate` mint extension and `initialize_permanent_delegate`.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{read_optional_address, Extension},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 32-byte `PermanentDelegate` extension (optional authority to transfer/burn any account).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct PermanentDelegate(pub [u8; 32]);

unsafe impl Pod for PermanentDelegate {}
unsafe impl Zeroable for PermanentDelegate {}
impl Extension for PermanentDelegate {
    const TYPE: u16 = 12; // ExtensionType::PermanentDelegate
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl PermanentDelegate {
    pub fn delegate(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
}

/// Initializes `PermanentDelegate` on a mint. Must be called before `initialize_mint(_signed)`.
/// Wire encoding: discriminant `35` followed by a non-optional 32-byte `delegate`.
pub fn initialize_permanent_delegate(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    delegate: &Address,
) -> Result<()> {
    initialize_permanent_delegate_signed(program, mint, delegate, &[])
}

#[inline(never)]
pub fn initialize_permanent_delegate_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    delegate: &Address,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    super::validate_token_2022_program(&program)?;
    #[cfg(not(feature = "pinocchio"))]
    {
        let mut data = vec![35u8];
        data.extend_from_slice(delegate.as_ref());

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
        let ix =
            ::pinocchio_token_2022::instructions::permanent_delegate::InitializePermanentDelegate {
                mint: &mint.info.view,
                delegate: delegate.as_address(),
                token_program: program.info.view.address(),
            };
        ix.invoke()
    }
}
