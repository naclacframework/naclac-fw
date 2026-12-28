//! Each extension type against the official Token-2022 definition: type number, account kind,
//! length, and the offset every accessor reads from.

use {
    crate::{extensions::*, prelude::Address},
    bytemuck::Pod,
    core::mem::offset_of,
    spl_token_2022_interface::extension::{self as official, Extension as OfficialExtension},
    spl_token_group_interface::state as official_group,
};

type OfficialDefaultState = official::default_account_state::DefaultAccountState;
type OfficialNonTransferableAccount = official::non_transferable::NonTransferableAccount;
type OfficialInterestBearing = official::interest_bearing_mint::InterestBearingConfig;
type OfficialPermissionedBurn = official::permissioned_burn::PermissionedBurnConfig;

/// Asserts `Ours` carries the official type number, account kind and length, with alignment 1.
fn matches_official<Ours: Extension, Theirs: OfficialExtension + Pod>() {
    assert!(Ours::TYPE == Theirs::TYPE as u16);
    assert!(Ours::ACCOUNT_TYPE == Theirs::TYPE.get_account_type() as u8);
    assert!(core::mem::size_of::<Ours>() == core::mem::size_of::<Theirs>());
    assert!(core::mem::align_of::<Ours>() == 1);
}

/// Bytes that differ at every offset, so a reader at the wrong one is caught.
fn pattern<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| i as u8 + 1)
}

/// The `N` bytes of `data` at `offset`.
fn at<const N: usize>(data: &[u8], offset: usize) -> [u8; N] {
    core::array::from_fn(|i| data[offset + i])
}

fn raw(address: Option<Address>) -> Option<[u8; 32]> {
    address.map(|address| address.to_bytes())
}

#[test]
fn every_extension_has_the_official_type_kind_and_length() {
    matches_official::<TransferFeeConfig, official::transfer_fee::TransferFeeConfig>();
    matches_official::<TransferFeeAmount, official::transfer_fee::TransferFeeAmount>();
    matches_official::<MintCloseAuthority, official::mint_close_authority::MintCloseAuthority>();
    matches_official::<DefaultAccountState, OfficialDefaultState>();
    matches_official::<ImmutableOwner, official::immutable_owner::ImmutableOwner>();
    matches_official::<MemoTransfer, official::memo_transfer::MemoTransfer>();
    matches_official::<NonTransferable, official::non_transferable::NonTransferable>();
    matches_official::<NonTransferableAccount, OfficialNonTransferableAccount>();
    matches_official::<InterestBearingConfig, OfficialInterestBearing>();
    matches_official::<CpiGuard, official::cpi_guard::CpiGuard>();
    matches_official::<PermanentDelegate, official::permanent_delegate::PermanentDelegate>();
    matches_official::<TransferHook, official::transfer_hook::TransferHook>();
    matches_official::<TransferHookAccount, official::transfer_hook::TransferHookAccount>();
    matches_official::<MetadataPointer, official::metadata_pointer::MetadataPointer>();
    matches_official::<GroupPointer, official::group_pointer::GroupPointer>();
    matches_official::<TokenGroup, official_group::TokenGroup>();
    matches_official::<GroupMemberPointer, official::group_member_pointer::GroupMemberPointer>();
    matches_official::<TokenGroupMember, official_group::TokenGroupMember>();
    matches_official::<ScaledUiAmountConfig, official::scaled_ui_amount::ScaledUiAmountConfig>();
    matches_official::<PausableConfig, official::pausable::PausableConfig>();
    matches_official::<PausableAccount, official::pausable::PausableAccount>();
    matches_official::<PermissionedBurnConfig, OfficialPermissionedBurn>();
}

#[test]
fn the_named_extension_types_are_the_official_numbers() {
    use official::ExtensionType;

    assert!(TOKEN_METADATA_EXTENSION_TYPE == ExtensionType::TokenMetadata as u16);
    let informational = [
        ExtensionType::MetadataPointer as u16,
        ExtensionType::TokenMetadata as u16,
        ExtensionType::GroupPointer as u16,
        ExtensionType::TokenGroup as u16,
        ExtensionType::GroupMemberPointer as u16,
        ExtensionType::TokenGroupMember as u16,
    ];
    assert!(INFORMATIONAL_MINT_EXTENSIONS == informational);
}

#[test]
fn the_transfer_fee_fields_read_from_the_official_offsets() {
    type Config = official::transfer_fee::TransferFeeConfig;
    type Fee = official::transfer_fee::TransferFee;

    let data = pattern::<108>();
    let ours = TransferFeeConfig(data);
    let config_authority = offset_of!(Config, transfer_fee_config_authority);
    let withdraw_authority = offset_of!(Config, withdraw_withheld_authority);
    let withheld = offset_of!(Config, withheld_amount);
    assert!(raw(ours.transfer_fee_config_authority()) == Some(at(&data, config_authority)));
    assert!(raw(ours.withdraw_withheld_authority()) == Some(at(&data, withdraw_authority)));
    assert!(ours.withheld_amount() == u64::from_le_bytes(at(&data, withheld)));

    let older = offset_of!(Config, older_transfer_fee);
    let newer = offset_of!(Config, newer_transfer_fee);
    let epoch = offset_of!(Fee, epoch);
    let maximum = offset_of!(Fee, maximum_fee);
    let points = offset_of!(Fee, transfer_fee_basis_points);
    let u64_at = |offset| u64::from_le_bytes(at(&data, offset));
    let u16_at = |offset| u16::from_le_bytes(at(&data, offset));
    assert!(ours.older_transfer_fee_epoch() == u64_at(older + epoch));
    assert!(ours.older_transfer_fee_maximum_fee() == u64_at(older + maximum));
    assert!(ours.older_transfer_fee_basis_points() == u16_at(older + points));
    assert!(ours.newer_transfer_fee_epoch() == u64_at(newer + epoch));
    assert!(ours.newer_transfer_fee_maximum_fee() == u64_at(newer + maximum));
    assert!(ours.newer_transfer_fee_basis_points() == u16_at(newer + points));

    let amount = TransferFeeAmount(pattern());
    assert!(amount.withheld_amount() == u64::from_le_bytes(pattern()));
}

#[test]
fn the_single_address_extensions_read_from_the_official_offset() {
    let data = pattern::<32>();
    let expected = Some(data);
    assert!(raw(MintCloseAuthority(data).close_authority()) == expected);
    assert!(raw(PermanentDelegate(data).delegate()) == expected);
    assert!(raw(PermissionedBurnConfig(data).authority()) == expected);

    let unset = [0u8; 32];
    assert!(MintCloseAuthority(unset).close_authority().is_none());
    assert!(PermanentDelegate(unset).delegate().is_none());
    assert!(PermissionedBurnConfig(unset).authority().is_none());
}

#[test]
fn the_two_address_extensions_read_from_the_official_offsets() {
    type Hook = official::transfer_hook::TransferHook;
    type Metadata = official::metadata_pointer::MetadataPointer;
    type Group = official::group_pointer::GroupPointer;
    type Member = official::group_member_pointer::GroupMemberPointer;

    let data = pattern::<64>();
    let address = |offset| Some(at::<32>(&data, offset));

    let hook = TransferHook(data);
    assert!(raw(hook.authority()) == address(offset_of!(Hook, authority)));
    assert!(raw(hook.program_id()) == address(offset_of!(Hook, program_id)));

    let metadata = MetadataPointer(data);
    assert!(raw(metadata.authority()) == address(offset_of!(Metadata, authority)));
    assert!(raw(metadata.metadata_address()) == address(offset_of!(Metadata, metadata_address)));

    let group = GroupPointer(data);
    assert!(raw(group.authority()) == address(offset_of!(Group, authority)));
    assert!(raw(group.group_address()) == address(offset_of!(Group, group_address)));

    let member = GroupMemberPointer(data);
    assert!(raw(member.authority()) == address(offset_of!(Member, authority)));
    assert!(raw(member.member_address()) == address(offset_of!(Member, member_address)));
}

#[test]
fn the_group_fields_read_from_the_official_offsets() {
    type Group = official_group::TokenGroup;
    type Member = official_group::TokenGroupMember;

    let data = pattern::<80>();
    let ours = TokenGroup(data);
    let authority = offset_of!(Group, update_authority);
    assert!(raw(ours.update_authority()) == Some(at(&data, authority)));
    assert!(ours.mint().to_bytes() == at(&data, offset_of!(Group, mint)));
    assert!(ours.size() == u64::from_le_bytes(at(&data, offset_of!(Group, size))));
    assert!(ours.max_size() == u64::from_le_bytes(at(&data, offset_of!(Group, max_size))));
    assert!(TokenGroup([0; 80]).update_authority().is_none());

    let data = pattern::<72>();
    let ours = TokenGroupMember(data);
    assert!(ours.mint().to_bytes() == at(&data, offset_of!(Member, mint)));
    assert!(ours.group().to_bytes() == at(&data, offset_of!(Member, group)));
    let number = offset_of!(Member, member_number);
    assert!(ours.member_number() == u64::from_le_bytes(at(&data, number)));
}

#[test]
fn the_interest_bearing_fields_read_from_the_official_offsets() {
    type Config = official::interest_bearing_mint::InterestBearingConfig;

    let data = pattern::<52>();
    let ours = InterestBearingConfig(data);
    let i64_at = |offset| i64::from_le_bytes(at(&data, offset));
    let i16_at = |offset| i16::from_le_bytes(at(&data, offset));
    let authority = offset_of!(Config, rate_authority);
    assert!(raw(ours.rate_authority()) == Some(at(&data, authority)));
    let initialized = offset_of!(Config, initialization_timestamp);
    assert!(ours.initialization_timestamp() == i64_at(initialized));
    let average = offset_of!(Config, pre_update_average_rate);
    assert!(ours.pre_update_average_rate() == i16_at(average));
    let updated = offset_of!(Config, last_update_timestamp);
    assert!(ours.last_update_timestamp() == i64_at(updated));
    assert!(ours.current_rate() == i16_at(offset_of!(Config, current_rate)));
}

#[test]
fn the_scaled_amount_fields_read_from_the_official_offsets() {
    type Config = official::scaled_ui_amount::ScaledUiAmountConfig;

    let data = pattern::<56>();
    let ours = ScaledUiAmountConfig(data);
    let authority = offset_of!(Config, authority);
    let multiplier = offset_of!(Config, multiplier);
    let effective = offset_of!(Config, new_multiplier_effective_timestamp);
    let next = offset_of!(Config, new_multiplier);
    assert!(raw(ours.authority()) == Some(at(&data, authority)));
    assert!(ours.multiplier().to_le_bytes() == at(&data, multiplier));
    assert!(ours.new_multiplier_effective_timestamp().to_le_bytes() == at(&data, effective));
    assert!(ours.new_multiplier().to_le_bytes() == at(&data, next));
}

#[test]
fn the_flag_and_state_extensions_read_their_byte() {
    type Config = official::pausable::PausableConfig;

    let mut data = pattern::<33>();
    let authority = offset_of!(Config, authority);
    let paused = offset_of!(Config, paused);
    assert!(raw(PausableConfig(data).authority()) == Some(at(&data, authority)));
    assert!(PausableConfig(data).paused());
    data[paused] = 0;
    assert!(!PausableConfig(data).paused());

    assert!(DefaultAccountState([2]).state() == 2);
    assert!(MemoTransfer([1]).require_incoming_transfer_memos());
    assert!(!MemoTransfer([0]).require_incoming_transfer_memos());
    assert!(CpiGuard([1]).lock_cpi());
    assert!(!CpiGuard([0]).lock_cpi());
    assert!(TransferHookAccount([1]).transferring());
    assert!(!TransferHookAccount([0]).transferring());
}
