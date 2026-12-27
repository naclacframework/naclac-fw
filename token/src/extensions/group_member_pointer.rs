//! `GroupMemberPointer` mint extension and its initialize/update CPIs.

use {
    super::{
        instruction::{pointer_setup_data, pointer_update_data, send_as, AUTHORIZED, SETUP},
        read_optional_address, Extension, Token2022Program,
    },
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Pod, Result, Zeroable},
};

/// Raw 64-byte `GroupMemberPointer` extension: `[authority: 32, member_address: 32]`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct GroupMemberPointer(pub [u8; 64]);

unsafe impl Pod for GroupMemberPointer {}
unsafe impl Zeroable for GroupMemberPointer {}
impl Extension for GroupMemberPointer {
    const TYPE: u16 = 22; // ExtensionType::GroupMemberPointer
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl GroupMemberPointer {
    pub fn authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn member_address(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
}

pub(crate) const GROUP_MEMBER_POINTER: u8 = 41;

#[inline(never)]
fn initialize_group_member_pointer(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: Option<&Address>,
    member_address: Option<&Address>,
) -> Result<()> {
    let data = pointer_setup_data(GROUP_MEMBER_POINTER, authority, member_address)?;
    send_as(program, [mint.into()], SETUP, &data, &[])
}

#[inline(never)]
fn update_group_member_pointer_signed(
    program: CpiHandle<'_>,
    mint: CpiHandleMut<'_>,
    authority: CpiHandle<'_>,
    member_address: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = pointer_update_data(GROUP_MEMBER_POINTER, member_address)?;
    send_as(
        program,
        [mint.into(), authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

pub trait GroupMemberPointerCpi: Token2022Program {
    /// Initializes `GroupMemberPointer` on a mint; call before `initialize_mint`.
    fn initialize_group_member_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: Option<&Address>,
        member_address: Option<&Address>,
    ) -> Result<()> {
        initialize_group_member_pointer(self.token_2022_handle()?, mint, authority, member_address)
    }

    /// Changes the member address, signed by the pointer authority.
    fn update_group_member_pointer(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        member_address: Option<&Address>,
    ) -> Result<()> {
        self.update_group_member_pointer_signed(mint, authority, member_address, &[])
    }

    fn update_group_member_pointer_signed(
        &self,
        mint: CpiHandleMut<'_>,
        authority: CpiHandle<'_>,
        member_address: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_group_member_pointer_signed(
            self.token_2022_handle()?,
            mint,
            authority,
            member_address,
            signer_seeds,
        )
    }
}

impl<P: Token2022Program> GroupMemberPointerCpi for P {}
