//! `PermanentDelegate` mint extension and its initialize CPI.

#[cfg(not(feature = "pinocchio"))]
use crate::prelude::vec;
#[cfg(not(feature = "pinocchio"))]
use crate::wrappers::ToAddress;
use {
    super::{read_optional_address, Extension, Token2022Program},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, Pod, Result, Zeroable},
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

/// Discriminant `35` followed by a non-optional 32-byte `delegate`.
#[inline(never)]
fn initialize_permanent_delegate(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    delegate: &Address,
) -> Result<()> {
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
        crate::cpi::invoke_signed(&ix, &accounts, &[])
    }

    #[cfg(feature = "pinocchio")]
    {
        let ix =
            ::pinocchio_token_2022::instructions::permanent_delegate::InitializePermanentDelegate {
                mint: &mint.info.view,
                delegate: delegate.as_address(),
                token_program: program.info.view.address(),
            };
        ix.invoke()
    }
}

pub trait PermanentDelegateCpi: Token2022Program {
    /// Initializes `PermanentDelegate` on a mint; call before `initialize_mint`.
    fn initialize_permanent_delegate(
        &self,
        mint: CpiHandleMut<'_>,
        delegate: &Address,
    ) -> Result<()> {
        initialize_permanent_delegate(self.token_2022_handle()?, mint, delegate)
    }
}

impl<P: Token2022Program> PermanentDelegateCpi for P {}
