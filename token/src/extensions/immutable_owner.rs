//! `ImmutableOwner` token-account extension and its initialize CPI.

use {
    super::{
        instruction::{send_as, SETUP},
        Extension, Token2022Program,
    },
    crate::prelude::{CpiHandle, CpiHandleMut, Pod, Result, Zeroable},
};

/// Zero-byte `ImmutableOwner` marker preventing owner reassignment via `SetAuthority`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct ImmutableOwner;

unsafe impl Pod for ImmutableOwner {}
unsafe impl Zeroable for ImmutableOwner {}
impl Extension for ImmutableOwner {
    const TYPE: u16 = 7; // ExtensionType::ImmutableOwner
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

/// `InitializeImmutableOwner`, which has no payload.
pub(crate) const IMMUTABLE_OWNER_DATA: [u8; 1] = [22];

#[inline(never)]
fn initialize_immutable_owner(program: CpiHandle<'_>, account: CpiHandleMut<'_>) -> Result<()> {
    send_as(program, [account.into()], SETUP, &IMMUTABLE_OWNER_DATA, &[])
}

pub trait ImmutableOwnerCpi: Token2022Program {
    /// Initializes `ImmutableOwner`; call before `initialize_account`.
    fn initialize_immutable_owner(&self, account: CpiHandleMut<'_>) -> Result<()> {
        initialize_immutable_owner(self.token_2022_handle()?, account)
    }
}

impl<P: Token2022Program> ImmutableOwnerCpi for P {}
