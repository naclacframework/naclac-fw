//! CPI wrappers and `Extension` impls for `spl-token-group-interface` (`TokenGroup`,
//! `TokenGroupMember`). The data is encoded from the interface's discriminators, because its
//! builders' `Debug`-requiring `.expect(...)` would pull `core::fmt` into on-chain binaries.

use {
    super::{
        instruction::{optional_address, send_as, AUTHORIZED},
        Extension, Token2022Program,
    },
    crate::{
        prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, Result},
        token::invoke::Role,
    },
    spl_discriminator::SplDiscriminate,
    spl_token_group_interface::instruction::{
        InitializeGroup, InitializeMember, UpdateGroupAuthority, UpdateGroupMaxSize,
    },
};

impl Extension for spl_token_group_interface::state::TokenGroup {
    const TYPE: u16 = 21;
    const ACCOUNT_TYPE: u8 = 1;
}

impl Extension for spl_token_group_interface::state::TokenGroupMember {
    const TYPE: u16 = 23;
    const ACCOUNT_TYPE: u8 = 1;
}

/// The roles of `[group, mint, mint authority]`.
pub(crate) const TOKEN_GROUP_ROLES: [Role; 3] =
    [Role::Writable, Role::Readonly, Role::ReadonlySigner];

/// The roles of `[member, member mint, member mint authority, group, group update authority]`.
pub(crate) const TOKEN_GROUP_MEMBER_ROLES: [Role; 5] = [
    Role::Writable,
    Role::Readonly,
    Role::ReadonlySigner,
    Role::Writable,
    Role::ReadonlySigner,
];

/// `InitializeGroup`: the update authority (all zeros for `None`), then the max size.
pub(crate) fn token_group_setup_data(
    update_authority: Option<&Address>,
    max_size: u64,
) -> Result<[u8; 48]> {
    let mut data = [0u8; 48];
    data[..8].copy_from_slice(InitializeGroup::SPL_DISCRIMINATOR_SLICE);
    data[8..40].copy_from_slice(&optional_address(update_authority)?);
    data[40..48].copy_from_slice(&max_size.to_le_bytes());
    Ok(data)
}

/// `UpdateGroupMaxSize`.
pub(crate) fn token_group_max_size_data(max_size: u64) -> [u8; 16] {
    let mut data = [0u8; 16];
    data[..8].copy_from_slice(UpdateGroupMaxSize::SPL_DISCRIMINATOR_SLICE);
    data[8..16].copy_from_slice(&max_size.to_le_bytes());
    data
}

/// `UpdateGroupAuthority`: the new authority, all zeros for `None`.
pub(crate) fn token_group_authority_data(new_authority: Option<&Address>) -> Result<[u8; 40]> {
    let mut data = [0u8; 40];
    data[..8].copy_from_slice(UpdateGroupAuthority::SPL_DISCRIMINATOR_SLICE);
    data[8..40].copy_from_slice(&optional_address(new_authority)?);
    Ok(data)
}

/// `InitializeMember`, which has no payload.
pub(crate) fn token_group_member_data() -> [u8; 8] {
    let mut data = [0u8; 8];
    data.copy_from_slice(InitializeMember::SPL_DISCRIMINATOR_SLICE);
    data
}

#[inline(never)]
fn initialize_token_group_signed(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    mint_authority: CpiHandle<'_>,
    update_authority: Option<&Address>,
    max_size: u64,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = token_group_setup_data(update_authority, max_size)?;
    send_as(
        program,
        [group.into(), mint, mint_authority],
        TOKEN_GROUP_ROLES,
        &data,
        signer_seeds,
    )
}

#[inline(never)]
fn update_token_group_max_size_signed(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    max_size: u64,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = token_group_max_size_data(max_size);
    send_as(
        program,
        [group.into(), update_authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

#[inline(never)]
fn update_token_group_authority_signed(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    new_authority: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let data = token_group_authority_data(new_authority)?;
    send_as(
        program,
        [group.into(), current_authority],
        AUTHORIZED,
        &data,
        signer_seeds,
    )
}

pub struct TokenGroupMemberInitializeAccounts<'a> {
    pub member: CpiHandleMut<'a>,
    pub member_mint: CpiHandle<'a>,
    pub member_mint_authority: CpiHandle<'a>,
    pub group: CpiHandleMut<'a>,
    pub group_update_authority: CpiHandle<'a>,
}

#[inline(never)]
fn initialize_token_group_member_signed(
    program: CpiHandle<'_>,
    accounts: TokenGroupMemberInitializeAccounts<'_>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let TokenGroupMemberInitializeAccounts {
        member,
        member_mint,
        member_mint_authority,
        group,
        group_update_authority,
    } = accounts;
    send_as(
        program,
        [
            member.into(),
            member_mint,
            member_mint_authority,
            group.into(),
            group_update_authority,
        ],
        TOKEN_GROUP_MEMBER_ROLES,
        &token_group_member_data(),
        signer_seeds,
    )
}

pub trait TokenGroupCpi: Token2022Program {
    /// Initializes a `TokenGroup` on a rent-exempt account, after `initialize_mint`.
    fn initialize_token_group(
        &self,
        group: CpiHandleMut<'_>,
        mint: CpiHandle<'_>,
        mint_authority: CpiHandle<'_>,
        update_authority: Option<&Address>,
        max_size: u64,
    ) -> Result<()> {
        self.initialize_token_group_signed(
            group,
            mint,
            mint_authority,
            update_authority,
            max_size,
            &[],
        )
    }

    fn initialize_token_group_signed(
        &self,
        group: CpiHandleMut<'_>,
        mint: CpiHandle<'_>,
        mint_authority: CpiHandle<'_>,
        update_authority: Option<&Address>,
        max_size: u64,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        initialize_token_group_signed(
            self.token_2022_handle()?,
            group,
            mint,
            mint_authority,
            update_authority,
            max_size,
            signer_seeds,
        )
    }

    /// Changes the group's max member count; it cannot go below the current count.
    fn update_token_group_max_size(
        &self,
        group: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        max_size: u64,
    ) -> Result<()> {
        self.update_token_group_max_size_signed(group, update_authority, max_size, &[])
    }

    fn update_token_group_max_size_signed(
        &self,
        group: CpiHandleMut<'_>,
        update_authority: CpiHandle<'_>,
        max_size: u64,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_token_group_max_size_signed(
            self.token_2022_handle()?,
            group,
            update_authority,
            max_size,
            signer_seeds,
        )
    }

    /// Changes the group's update authority; `None` removes it permanently.
    fn update_token_group_authority(
        &self,
        group: CpiHandleMut<'_>,
        current_authority: CpiHandle<'_>,
        new_authority: Option<&Address>,
    ) -> Result<()> {
        self.update_token_group_authority_signed(group, current_authority, new_authority, &[])
    }

    fn update_token_group_authority_signed(
        &self,
        group: CpiHandleMut<'_>,
        current_authority: CpiHandle<'_>,
        new_authority: Option<&Address>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        update_token_group_authority_signed(
            self.token_2022_handle()?,
            group,
            current_authority,
            new_authority,
            signer_seeds,
        )
    }

    /// Initializes a `TokenGroupMember`, after the member mint and the group exist.
    fn initialize_token_group_member(
        &self,
        accounts: TokenGroupMemberInitializeAccounts<'_>,
    ) -> Result<()> {
        self.initialize_token_group_member_signed(accounts, &[])
    }

    fn initialize_token_group_member_signed(
        &self,
        accounts: TokenGroupMemberInitializeAccounts<'_>,
        signer_seeds: &[CpiSigner<'_, '_>],
    ) -> Result<()> {
        initialize_token_group_member_signed(self.token_2022_handle()?, accounts, signer_seeds)
    }
}

impl<P: Token2022Program> TokenGroupCpi for P {}
