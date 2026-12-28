// ===========================================================================
// group_relationship.rs — add/remove assets, collections, and child groups
// ===========================================================================

//! The 6 remaining `GroupV1` relationship instructions
//! (`AddAssetsToGroupV1`/`RemoveAssetsFromGroupV1`,
//! `AddCollectionsToGroupV1`/`RemoveCollectionsFromGroupV1`,
//! `AddGroupsToGroupV1`/`RemoveGroupsFromGroupV1`). Each is written out
//! explicitly rather than through a shared macro — an earlier attempt at
//! one hid three real per-instruction differences that only surfaced at
//! compile time: `AddAssetsToGroupV1`/`AddCollectionsToGroupV1` have *no*
//! args parameter at all (not even an empty struct — verified via the real
//! SDK: `instruction_with_remaining_accounts(&self, remaining_accounts)`,
//! one parameter, no args); `AddGroupsToGroupV1`/`RemoveGroupsFromGroupV1`
//! name their group field `parent_group`, not `group`; and the four
//! "Remove"/`AddGroupsToGroupV1` instructions carry a redundant
//! `Vec<Address>` arg used purely to cross-validate `remaining_accounts`
//! position-by-position (verified in the real processors, e.g.
//! `add_groups_to_group.rs`: `if child_info.key != &args.groups[i] { ...
//! IncorrectAccount ... }`) — this file derives that list from `items`'
//! own addresses rather than asking the caller to pass the same data
//! twice.
//!
//! All six share the same fixed-account shape otherwise — `group`/
//! `parent_group`, `payer`, `authority` (optional), `system_program` —
//! plus `remaining_accounts`: one *writable* account per item, since
//! adding/removing a relationship writes to both sides where relevant
//! (e.g. `AddGroupsToGroupV1` pushes onto the child's own `parent_groups`
//! list, not just the parent's `groups` list).
//!
//! `items` is a borrowed `&[CpiHandleMut]`, not owned — building a
//! `CpiHandle` from each only needs to read+copy its `info: UncheckedAccount`
//! (both fields are `pub`), which `UncheckedAccount::to_cpi_handle()` (an
//! existing `naclac-core` trait method) already does without consuming the
//! `CpiHandleMut`. On
//! `pinocchio` the account list is capped at `MAX_CPI_ACCOUNTS` (the
//! framework's own existing CPI-account bound) — see
//! `invoke_group_relationship_pinocchio`.

use crate::prelude::*;

/// Accounts consumed by every function in this file — mirrors the real
/// `Add*ToGroupV1`/`Remove*FromGroupV1` instructions' fixed accounts
/// exactly (identical across all six; `group` doubles as `parent_group`
/// for the groups-to-group variants).
pub struct GroupRelationshipAccounts<'a> {
    pub group: CpiHandleMut<'a>,
    pub payer: CpiHandleMut<'a>,
    pub authority: Option<CpiHandle<'a>>,
    pub system_program: CpiHandle<'a>,
}

/// `pinocchio`-only: shared account-list/CPI-invoke mechanics for all six
/// instructions in this file — same 4 fixed accounts, differing only in
/// discriminator and whether `pubkey_arg_data` (the redundant
/// cross-validation list some of the six carry) is written. `items` is
/// capped at `MAX_CPI_ACCOUNTS - 4` (the fixed accounts) — no real
/// protocol maximum exists, but that's the ceiling of one pinocchio CPI.
#[cfg(feature = "pinocchio")]
#[inline(never)]
fn invoke_group_relationship_pinocchio(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    discriminator: u8,
    include_pubkey_arg: bool,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    const FIXED_ACCOUNTS: usize = 4;
    const MAX_ITEMS: usize = MAX_CPI_ACCOUNTS - FIXED_ACCOUNTS;
    if items.len() > MAX_ITEMS {
        return Err(NaclacError::TooManyCpiAccounts.into());
    }

    let mut data = crate::fixed_buf::FixedBuf::<{ 1 + 4 + MAX_ITEMS * 32 }>::new();
    data.push(discriminator);
    if include_pubkey_arg {
        data.extend_from_slice(&(items.len() as u32).to_le_bytes());
        for item in items {
            data.extend_from_slice(item.info.address().as_ref());
        }
    }

    let group_handle: CpiHandle<'_> = CpiHandle::from(accounts.group);
    let payer_handle: CpiHandle<'_> = CpiHandle::from(accounts.payer);
    let authority_is_some = accounts.authority.is_some();
    let authority_handle = accounts.authority.unwrap_or(program);

    // Each handle with whether it is sent writable and as a signer.
    let fixed: [(CpiHandle<'_>, bool, bool); FIXED_ACCOUNTS] = [
        (group_handle, true, false),
        (payer_handle, true, true),
        (authority_handle, false, authority_is_some),
        (accounts.system_program, false, false),
    ];
    let writable_items = items.iter().map(|item| (item.as_handle(), true, false));
    crate::cpi::invoke_signed_pinocchio_listed(
        &program,
        fixed.into_iter().chain(writable_items),
        data.as_slice(),
        signer_seeds,
    )
}

/// `solana`-only: builds the raw `Instruction` shared by all six functions
/// below — discriminator + (if `include_pubkey_arg`) a `Vec<Address>` of
/// `items`' own addresses (the redundant cross-validation list some of the
/// six carry — see this file's header) + the same 4 fixed accounts as
/// `invoke_group_relationship_pinocchio`, plus one writable meta per item.
#[cfg(not(feature = "pinocchio"))]
fn build_group_relationship_instruction(
    accounts: &GroupRelationshipAccounts<'_>,
    discriminator: u8,
    include_pubkey_arg: bool,
    items: &[CpiHandleMut<'_>],
) -> solana_instruction::Instruction {
    let mut data = crate::prelude::Vec::new();
    data.push(discriminator);
    if include_pubkey_arg {
        data.extend_from_slice(&(items.len() as u32).to_le_bytes());
        for item in items {
            data.extend_from_slice(item.address().as_ref());
        }
    }

    let mut accounts_meta = vec![
        solana_instruction::AccountMeta::new(accounts.group.address(), false),
        solana_instruction::AccountMeta::new(accounts.payer.address(), true),
        match &accounts.authority {
            Some(a) => solana_instruction::AccountMeta::new_readonly(a.address(), true),
            None => solana_instruction::AccountMeta::new_readonly(crate::ID, false),
        },
        solana_instruction::AccountMeta::new_readonly(accounts.system_program.address(), false),
    ];
    for item in items {
        accounts_meta.push(solana_instruction::AccountMeta::new(item.address(), false));
    }

    solana_instruction::Instruction {
        program_id: crate::ID,
        accounts: accounts_meta,
        data,
    }
}

/// `solana`-only: shared account-list/CPI-invoke mechanics, mirroring
/// `invoke_group_relationship_pinocchio` above.
#[cfg(not(feature = "pinocchio"))]
fn invoke_group_relationship_solana(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    ix: solana_instruction::Instruction,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    let mut cpi_accounts: crate::prelude::Vec<CpiHandle<'_>> =
        crate::prelude::Vec::with_capacity(5 + items.len());
    cpi_accounts.push(CpiHandle::from(accounts.group));
    cpi_accounts.push(CpiHandle::from(accounts.payer));
    cpi_accounts.push(accounts.authority.unwrap_or(program));
    cpi_accounts.push(accounts.system_program);
    cpi_accounts.extend(items.iter().map(CpiHandleMut::as_handle));
    cpi_accounts.push(program);
    crate::cpi::invoke_signed(&ix, &cpi_accounts, signer_seeds)
}

/// Adds `items` (`Asset` accounts) to a group via a real `AddAssetsToGroupV1`
/// CPI (discriminator `35`, no args at all).
pub fn add_assets_to_group_signed(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = build_group_relationship_instruction(&accounts, 35u8, false, items);
        invoke_group_relationship_solana(program, accounts, ix, items, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        invoke_group_relationship_pinocchio(program, accounts, 35u8, false, items, signer_seeds)
    }
}

/// Removes `items` (`Asset` accounts) from a group via a real
/// `RemoveAssetsFromGroupV1` CPI (discriminator `36`).
pub fn remove_assets_from_group_signed(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = build_group_relationship_instruction(&accounts, 36u8, true, items);
        invoke_group_relationship_solana(program, accounts, ix, items, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        invoke_group_relationship_pinocchio(program, accounts, 36u8, true, items, signer_seeds)
    }
}

/// Adds `items` (`Collection` accounts) to a group via a real
/// `AddCollectionsToGroupV1` CPI (discriminator `33`, no args at all).
pub fn add_collections_to_group_signed(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = build_group_relationship_instruction(&accounts, 33u8, false, items);
        invoke_group_relationship_solana(program, accounts, ix, items, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        invoke_group_relationship_pinocchio(program, accounts, 33u8, false, items, signer_seeds)
    }
}

/// Removes `items` (`Collection` accounts) from a group via a real
/// `RemoveCollectionsFromGroupV1` CPI (discriminator `34`).
pub fn remove_collections_from_group_signed(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = build_group_relationship_instruction(&accounts, 34u8, true, items);
        invoke_group_relationship_solana(program, accounts, ix, items, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        invoke_group_relationship_pinocchio(program, accounts, 34u8, true, items, signer_seeds)
    }
}

/// Adds `items` (child `GroupV1` accounts) to `accounts.group` (acting as
/// the parent) via a real `AddGroupsToGroupV1` CPI (discriminator `37`).
/// Real SDK field is `parent_group`, not `group` — verified, not assumed
/// uniform with the other five.
pub fn add_groups_to_group_signed(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = build_group_relationship_instruction(&accounts, 37u8, true, items);
        invoke_group_relationship_solana(program, accounts, ix, items, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        invoke_group_relationship_pinocchio(program, accounts, 37u8, true, items, signer_seeds)
    }
}

/// Removes `items` (child `GroupV1` accounts) from `accounts.group` (acting
/// as the parent) via a real `RemoveGroupsFromGroupV1` CPI (discriminator
/// `38`). Real SDK field is `parent_group`, not `group`.
pub fn remove_groups_from_group_signed(
    program: CpiHandle<'_>,
    accounts: GroupRelationshipAccounts<'_>,
    items: &[CpiHandleMut<'_>],
    signer_seeds: &[crate::prelude::CpiSigner<'_, '_>],
) -> Result<()> {
    #[cfg(not(feature = "pinocchio"))]
    {
        let ix = build_group_relationship_instruction(&accounts, 38u8, true, items);
        invoke_group_relationship_solana(program, accounts, ix, items, signer_seeds)
    }

    #[cfg(feature = "pinocchio")]
    {
        invoke_group_relationship_pinocchio(program, accounts, 38u8, true, items, signer_seeds)
    }
}
