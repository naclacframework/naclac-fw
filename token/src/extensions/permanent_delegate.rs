//! `PermanentDelegate` mint extension and its initialize CPI.

use {
    super::{
        instruction::{send_as, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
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

/// `[35, delegate]`.
pub(crate) fn permanent_delegate_data(delegate: &Address) -> [u8; 33] {
    let mut data = [0u8; 33];
    data[0] = 35;
    data[1..33].copy_from_slice(delegate.as_ref());
    data
}

#[inline(never)]
fn initialize_permanent_delegate(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    delegate: &Address,
) -> Result<()> {
    let data = permanent_delegate_data(delegate);
    send_as(program, [mint.into()], SETUP, &data, &[])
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
