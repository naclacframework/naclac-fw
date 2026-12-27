//! CPI wrappers and `Extension` impls for `spl-token-group-interface` (`TokenGroup`,
//! `TokenGroupMember`). Instructions are dispatched via `invoke_interface_instruction` on both
//! runtimes; `InitializeGroup` and `UpdateGroupAuthority` are encoded directly from the interface
//! structs so the upstream constructors' `Debug`-requiring `.expect(...)` does not pull
//! `core::fmt` into on-chain binaries.

use {
    super::{Extension, Token2022Program},
    crate::prelude::{Address, CpiHandle, CpiHandleMut, CpiSigner, NaclacError, Result},
};

impl Extension for spl_token_group_interface::state::TokenGroup {
    const TYPE: u16 = 21;
    const ACCOUNT_TYPE: u8 = 1;
}

impl Extension for spl_token_group_interface::state::TokenGroupMember {
    const TYPE: u16 = 23;
    const ACCOUNT_TYPE: u8 = 1;
}

/// Initializes a `TokenGroup` on an allocated, rent-exempt account after
/// `initialize_mint(_signed)`.
fn initialize_token_group(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    mint: CpiHandle<'_>,
    mint_authority: CpiHandle<'_>,
    update_authority: Option<&Address>,
    max_size: u64,
) -> Result<()> {
    initialize_token_group_signed(
        program,
        group,
        mint,
        mint_authority,
        update_authority,
        max_size,
        &[],
    )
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
    // Encoded directly so upstream `initialize_group` does not pull in `core::fmt`.
    let maybe_update_authority =
        solana_nullable::MaybeNull::try_from(update_authority.map(super::ix_addr_ref))
            .map_err(|_| NaclacError::InvalidInstructionData)?;
    let data = spl_token_group_interface::instruction::InitializeGroup {
        update_authority: maybe_update_authority,
        max_size: max_size.into(),
    };
    let mut ix_data = crate::prelude::Vec::with_capacity(8 + core::mem::size_of_val(&data));
    ix_data.extend_from_slice(
        <spl_token_group_interface::instruction::InitializeGroup as spl_discriminator::SplDiscriminate>::SPL_DISCRIMINATOR_SLICE,
    );
    ix_data.extend_from_slice(bytemuck::bytes_of(&data));
    let ix = solana_instruction::Instruction {
        program_id: super::ix_addr(&program),
        accounts: crate::prelude::vec![
            solana_instruction::AccountMeta::new(super::ix_addr(&group.info), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&mint), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&mint_authority), true),
        ],
        data: ix_data,
    };
    let accounts = [CpiHandle::from(group), mint, mint_authority, program];
    super::invoke_interface_instruction(&ix, &accounts, signer_seeds)
}

/// Updates a `TokenGroup`'s max member count (fails if below current member count).
fn update_token_group_max_size(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    max_size: u64,
) -> Result<()> {
    update_token_group_max_size_signed(program, group, update_authority, max_size, &[])
}

#[inline(never)]
fn update_token_group_max_size_signed(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    update_authority: CpiHandle<'_>,
    max_size: u64,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    let ix = spl_token_group_interface::instruction::update_group_max_size(
        &super::ix_addr(&program),
        &super::ix_addr(&group.info),
        &super::ix_addr(&update_authority),
        max_size,
    );
    let accounts = [CpiHandle::from(group), update_authority, program];
    super::invoke_interface_instruction(&ix, &accounts, signer_seeds)
}

/// Updates a `TokenGroup`'s update authority (`None` removes it permanently).
fn update_token_group_authority(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    new_authority: Option<&Address>,
) -> Result<()> {
    update_token_group_authority_signed(program, group, current_authority, new_authority, &[])
}

#[inline(never)]
fn update_token_group_authority_signed(
    program: CpiHandle<'_>,
    group: CpiHandleMut<'_>,
    current_authority: CpiHandle<'_>,
    new_authority: Option<&Address>,
    signer_seeds: &[CpiSigner<'_, '_>],
) -> Result<()> {
    // Encoded directly so upstream `update_group_authority`'s `.expect(...)` skips `core::fmt`.
    let maybe_new_authority =
        solana_nullable::MaybeNull::try_from(new_authority.map(super::ix_addr_ref))
            .map_err(|_| NaclacError::InvalidInstructionData)?;
    let data = spl_token_group_interface::instruction::UpdateGroupAuthority {
        new_authority: maybe_new_authority,
    };
    let mut ix_data = crate::prelude::Vec::with_capacity(8 + core::mem::size_of_val(&data));
    ix_data.extend_from_slice(
        <spl_token_group_interface::instruction::UpdateGroupAuthority as spl_discriminator::SplDiscriminate>::SPL_DISCRIMINATOR_SLICE,
    );
    ix_data.extend_from_slice(bytemuck::bytes_of(&data));
    let ix = solana_instruction::Instruction {
        program_id: super::ix_addr(&program),
        accounts: crate::prelude::vec![
            solana_instruction::AccountMeta::new(super::ix_addr(&group.info), false),
            solana_instruction::AccountMeta::new_readonly(super::ix_addr(&current_authority), true),
        ],
        data: ix_data,
    };
    let accounts = [CpiHandle::from(group), current_authority, program];
    super::invoke_interface_instruction(&ix, &accounts, signer_seeds)
}

pub struct TokenGroupMemberInitializeAccounts<'a> {
    pub member: CpiHandleMut<'a>,
    pub member_mint: CpiHandle<'a>,
    pub member_mint_authority: CpiHandle<'a>,
    pub group: CpiHandleMut<'a>,
    pub group_update_authority: CpiHandle<'a>,
}

/// Initializes a `TokenGroupMember` on an allocated, rent-exempt account after
/// `initialize_mint(_signed)` and `initialize_token_group`.
fn initialize_token_group_member(
    program: CpiHandle<'_>,
    accounts: TokenGroupMemberInitializeAccounts<'_>,
) -> Result<()> {
    initialize_token_group_member_signed(program, accounts, &[])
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

    let ix = spl_token_group_interface::instruction::initialize_member(
        &super::ix_addr(&program),
        &super::ix_addr(&member.info),
        &super::ix_addr(&member_mint),
        &super::ix_addr(&member_mint_authority),
        &super::ix_addr(&group.info),
        &super::ix_addr(&group_update_authority),
    );
    let cpi_accounts = [
        CpiHandle::from(member),
        member_mint,
        member_mint_authority,
        CpiHandle::from(group),
        group_update_authority,
        program,
    ];
    super::invoke_interface_instruction(&ix, &cpi_accounts, signer_seeds)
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
        initialize_token_group(
            self.token_2022_handle()?,
            group,
            mint,
            mint_authority,
            update_authority,
            max_size,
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
        update_token_group_max_size(self.token_2022_handle()?, group, update_authority, max_size)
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
        update_token_group_authority(
            self.token_2022_handle()?,
            group,
            current_authority,
            new_authority,
        )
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
        initialize_token_group_member(self.token_2022_handle()?, accounts)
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
