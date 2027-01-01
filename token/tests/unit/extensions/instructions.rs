//! Every hand-encoded extension instruction against the official builder: the data on both
//! runtimes, and the account roles on `solana`.

use {
    crate::{
        extensions::{
            default_account_state::{
                default_account_state_setup_data, default_account_state_update_data,
            },
            group_member_pointer::GROUP_MEMBER_POINTER,
            group_pointer::GROUP_POINTER,
            immutable_owner::IMMUTABLE_OWNER_DATA,
            instruction::{pointer_setup_data, pointer_update_data, AUTHORIZED, SETUP},
            interest_bearing_mint::{interest_bearing_rate_data, interest_bearing_setup_data},
            memo_transfer::{DISABLE_MEMO_TRANSFER, ENABLE_MEMO_TRANSFER},
            metadata_pointer::METADATA_POINTER,
            mint_close_authority::mint_close_authority_data,
            non_transferable::NON_TRANSFERABLE_DATA,
            pausable::{pausable_setup_data, PAUSE_DATA, RESUME_DATA},
            permanent_delegate::permanent_delegate_data,
            permissioned_burn::{
                permissioned_burn_checked_data, permissioned_burn_data,
                permissioned_burn_setup_data, PERMISSIONED_BURN_ROLES,
            },
            scaled_ui_amount::{scaled_ui_amount_setup_data, scaled_ui_amount_update_data},
            token_group::{
                token_group_authority_data, token_group_max_size_data, token_group_member_data,
                token_group_setup_data, TOKEN_GROUP_MEMBER_ROLES, TOKEN_GROUP_ROLES,
            },
            token_metadata::{
                token_metadata_authority_data, token_metadata_emit_data,
                with_token_metadata_field_data, with_token_metadata_key_data,
                with_token_metadata_setup_data, TokenMetadataInitializeParams,
                TOKEN_METADATA_EMIT_ROLES, TOKEN_METADATA_ROLES,
            },
            transfer_fee::{
                set_transfer_fee_data, transfer_checked_with_fee_data, transfer_fee_setup_data,
                withdraw_from_accounts_data, TransferCheckedWithFeeParams, HARVEST_DATA,
                WITHDRAW_FROM_MINT_DATA, WITHDRAW_FROM_MINT_ROLES,
            },
            transfer_hook::TRANSFER_HOOK,
            Field, PermissionedBurnCheckedParams,
        },
        test_support::key,
        token::{invoke::Role, TRANSFER_CHECKED_ROLES},
    },
    solana_instruction::Instruction,
    spl_token_2022_interface::{
        extension::{
            default_account_state, group_member_pointer, group_pointer, interest_bearing_mint,
            memo_transfer, metadata_pointer, pausable, permissioned_burn, scaled_ui_amount,
            transfer_fee, transfer_hook,
        },
        instruction,
        state::AccountState,
        ID as TOKEN_2022_ID,
    },
    spl_token_group_interface::instruction as group,
    spl_token_metadata_interface::{instruction as metadata, state::Field as OfficialField},
};

/// Asserts `official` carries `data` and takes its accounts in `roles`.
fn assert_matches(official: Instruction, data: &[u8], roles: &[Role]) {
    assert!(official.data == data);
    assert!(official.accounts.len() == roles.len());
    #[cfg(not(feature = "pinocchio"))]
    for (meta, role) in official.accounts.iter().zip(roles) {
        assert!((meta.is_signer, meta.is_writable) == role.flags());
    }
}

/// `assert_matches` for the builders that validate their arguments.
fn assert_built<E>(official: Result<Instruction, E>, data: &[u8], roles: &[Role]) {
    let Ok(official) = official else {
        panic!("the official builder accepts these arguments");
    };
    assert_matches(official, data, roles);
}

#[test]
fn the_pointers_and_the_hook_are_built_as_token_2022_builds_them() {
    macro_rules! check {
        ($builders:ident, $discriminator:expr) => {
            for (authority, address) in [(Some(1), Some(2)), (Some(1), None), (None, Some(2))] {
                let ours = pointer_setup_data(
                    $discriminator,
                    authority.map(key).as_ref(),
                    address.map(key).as_ref(),
                );
                let Ok(ours) = ours else {
                    panic!("no zero address");
                };
                let official = $builders::instruction::initialize(
                    &TOKEN_2022_ID,
                    &[3; 32].into(),
                    authority.map(|seed| [seed; 32].into()),
                    address.map(|seed| [seed; 32].into()),
                );
                assert_built(official, &ours, &SETUP);
            }
            for address in [Some(2), None] {
                let ours = pointer_update_data($discriminator, address.map(key).as_ref());
                let Ok(ours) = ours else {
                    panic!("no zero address");
                };
                let official = $builders::instruction::update(
                    &TOKEN_2022_ID,
                    &[3; 32].into(),
                    &[4; 32].into(),
                    &[],
                    address.map(|seed| [seed; 32].into()),
                );
                assert_built(official, &ours, &AUTHORIZED);
            }
        };
    }
    check!(metadata_pointer, METADATA_POINTER);
    check!(group_pointer, GROUP_POINTER);
    check!(group_member_pointer, GROUP_MEMBER_POINTER);
    check!(transfer_hook, TRANSFER_HOOK);
}

#[test]
fn the_mint_setups_are_built_as_token_2022_builds_them() {
    let mint = [1; 32].into();
    assert_built(
        instruction::initialize_mint_close_authority(&TOKEN_2022_ID, &mint, None),
        &[25, 0],
        &SETUP,
    );
    let (ours, len) = mint_close_authority_data(None);
    assert!(ours[..len] == [25, 0]);
    let (ours, len) = mint_close_authority_data(Some(&key(2)));
    assert_built(
        instruction::initialize_mint_close_authority(&TOKEN_2022_ID, &mint, Some(&[2; 32].into())),
        &ours[..len],
        &SETUP,
    );
    assert_built(
        instruction::initialize_permanent_delegate(&TOKEN_2022_ID, &mint, &[2; 32].into()),
        &permanent_delegate_data(&key(2)),
        &SETUP,
    );
    assert_built(
        instruction::initialize_non_transferable_mint(&TOKEN_2022_ID, &mint),
        &NON_TRANSFERABLE_DATA,
        &SETUP,
    );
    assert_built(
        instruction::initialize_immutable_owner(&TOKEN_2022_ID, &mint),
        &IMMUTABLE_OWNER_DATA,
        &SETUP,
    );
    assert_built(
        pausable::instruction::initialize(&TOKEN_2022_ID, &mint, &[2; 32].into()),
        &pausable_setup_data(&key(2)),
        &SETUP,
    );
    assert_built(
        permissioned_burn::instruction::initialize(&TOKEN_2022_ID, &mint, &[2; 32].into()),
        &permissioned_burn_setup_data(&key(2)),
        &SETUP,
    );
}

#[test]
fn the_state_rate_and_multiplier_instructions_match() {
    let mint = [1; 32].into();
    let authority = [2; 32].into();
    assert_built(
        default_account_state::instruction::initialize_default_account_state(
            &TOKEN_2022_ID,
            &mint,
            &AccountState::Frozen,
        ),
        &default_account_state_setup_data(2),
        &SETUP,
    );
    assert_built(
        default_account_state::instruction::update_default_account_state(
            &TOKEN_2022_ID,
            &mint,
            &authority,
            &[],
            &AccountState::Initialized,
        ),
        &default_account_state_update_data(1),
        &AUTHORIZED,
    );

    let Ok(ours) = interest_bearing_setup_data(Some(&key(2)), -5) else {
        panic!("no zero address");
    };
    assert_built(
        interest_bearing_mint::instruction::initialize(
            &TOKEN_2022_ID,
            &mint,
            Some([2; 32].into()),
            -5,
        ),
        &ours,
        &SETUP,
    );
    assert_built(
        interest_bearing_mint::instruction::update_rate(
            &TOKEN_2022_ID,
            &mint,
            &authority,
            &[],
            300,
        ),
        &interest_bearing_rate_data(300),
        &AUTHORIZED,
    );

    let Ok(ours) = scaled_ui_amount_setup_data(Some(&key(2)), 1.5) else {
        panic!("no zero address");
    };
    assert_built(
        scaled_ui_amount::instruction::initialize(&TOKEN_2022_ID, &mint, Some([2; 32].into()), 1.5),
        &ours,
        &SETUP,
    );
    assert_built(
        scaled_ui_amount::instruction::update_multiplier(
            &TOKEN_2022_ID,
            &mint,
            &authority,
            &[],
            2.5,
            -7,
        ),
        &scaled_ui_amount_update_data(2.5, -7),
        &AUTHORIZED,
    );
}

#[test]
fn the_memo_pause_and_burn_instructions_match() {
    let account = [1; 32].into();
    let mint = [2; 32].into();
    let authority = [3; 32].into();
    let burn_authority = [4; 32].into();
    assert_built(
        memo_transfer::instruction::enable_required_transfer_memos(
            &TOKEN_2022_ID,
            &account,
            &authority,
            &[],
        ),
        &ENABLE_MEMO_TRANSFER,
        &AUTHORIZED,
    );
    assert_built(
        memo_transfer::instruction::disable_required_transfer_memos(
            &TOKEN_2022_ID,
            &account,
            &authority,
            &[],
        ),
        &DISABLE_MEMO_TRANSFER,
        &AUTHORIZED,
    );
    assert_built(
        pausable::instruction::pause(&TOKEN_2022_ID, &mint, &authority, &[]),
        &PAUSE_DATA,
        &AUTHORIZED,
    );
    assert_built(
        pausable::instruction::resume(&TOKEN_2022_ID, &mint, &authority, &[]),
        &RESUME_DATA,
        &AUTHORIZED,
    );
    assert_built(
        permissioned_burn::instruction::burn(
            &TOKEN_2022_ID,
            &account,
            &mint,
            &burn_authority,
            &authority,
            &[],
            500,
        ),
        &permissioned_burn_data(500),
        &PERMISSIONED_BURN_ROLES,
    );
    assert_built(
        permissioned_burn::instruction::burn_checked(
            &TOKEN_2022_ID,
            &account,
            &mint,
            &burn_authority,
            &authority,
            &[],
            500,
            6,
        ),
        &permissioned_burn_checked_data(PermissionedBurnCheckedParams {
            amount: 500,
            decimals: 6,
        }),
        &PERMISSIONED_BURN_ROLES,
    );
}

#[test]
fn the_transfer_fee_instructions_match() {
    let mint = [1; 32].into();
    let source = [2; 32].into();
    let destination = [3; 32].into();
    let authority = [4; 32].into();
    for (config, withdraw) in [(Some(5), Some(6)), (Some(5), None), (None, Some(6))] {
        let (ours, len) = transfer_fee_setup_data(
            config.map(key).as_ref(),
            withdraw.map(key).as_ref(),
            250,
            9_000,
        );
        let config = config.map(|seed| [seed; 32].into());
        let withdraw = withdraw.map(|seed| [seed; 32].into());
        assert_built(
            transfer_fee::instruction::initialize_transfer_fee_config(
                &TOKEN_2022_ID,
                &mint,
                config.as_ref(),
                withdraw.as_ref(),
                250,
                9_000,
            ),
            &ours[..len],
            &SETUP,
        );
    }
    assert_built(
        transfer_fee::instruction::set_transfer_fee(
            &TOKEN_2022_ID,
            &mint,
            &authority,
            &[],
            250,
            9_000,
        ),
        &set_transfer_fee_data(250, 9_000),
        &AUTHORIZED,
    );
    let params = TransferCheckedWithFeeParams {
        amount: 100,
        decimals: 6,
        fee: 3,
    };
    assert_built(
        transfer_fee::instruction::transfer_checked_with_fee(
            &TOKEN_2022_ID,
            &source,
            &mint,
            &destination,
            &authority,
            &[],
            100,
            6,
            3,
        ),
        &transfer_checked_with_fee_data(params),
        &TRANSFER_CHECKED_ROLES,
    );
    assert_built(
        transfer_fee::instruction::withdraw_withheld_tokens_from_mint(
            &TOKEN_2022_ID,
            &mint,
            &destination,
            &authority,
            &[],
        ),
        &WITHDRAW_FROM_MINT_DATA,
        &WITHDRAW_FROM_MINT_ROLES,
    );
    assert_built(
        transfer_fee::instruction::withdraw_withheld_tokens_from_accounts(
            &TOKEN_2022_ID,
            &mint,
            &destination,
            &authority,
            &[],
            &[&source],
        ),
        &withdraw_from_accounts_data(1),
        &[
            Role::Readonly,
            Role::Writable,
            Role::ReadonlySigner,
            Role::Writable,
        ],
    );
    assert_built(
        transfer_fee::instruction::harvest_withheld_tokens_to_mint(
            &TOKEN_2022_ID,
            &mint,
            &[&source],
        ),
        &HARVEST_DATA,
        &[Role::Writable, Role::Writable],
    );
}

#[test]
fn the_group_instructions_match() {
    let program = [9; 32].into();
    let group_address = [1; 32].into();
    let mint = [2; 32].into();
    let authority = [3; 32].into();
    for update_authority in [Some(4), None] {
        let Ok(ours) = token_group_setup_data(update_authority.map(key).as_ref(), 10) else {
            panic!("no zero address");
        };
        let official = group::initialize_group(
            &program,
            &group_address,
            &mint,
            &authority,
            update_authority.map(|seed| [seed; 32].into()),
            10,
        );
        assert_matches(official, &ours, &TOKEN_GROUP_ROLES);

        let Ok(ours) = token_group_authority_data(update_authority.map(key).as_ref()) else {
            panic!("no zero address");
        };
        let official = group::update_group_authority(
            &program,
            &group_address,
            &authority,
            update_authority.map(|seed| [seed; 32].into()),
        );
        assert_matches(official, &ours, &AUTHORIZED);
    }
    assert_matches(
        group::update_group_max_size(&program, &group_address, &authority, 20),
        &token_group_max_size_data(20),
        &AUTHORIZED,
    );
    assert_matches(
        group::initialize_member(
            &program,
            &[5; 32].into(),
            &mint,
            &authority,
            &group_address,
            &[6; 32].into(),
        ),
        &token_group_member_data(),
        &TOKEN_GROUP_MEMBER_ROLES,
    );
}

#[test]
fn the_metadata_instructions_match() {
    let program = [9; 32].into();
    let account = [1; 32].into();
    let mint = [2; 32].into();
    let authority = [3; 32].into();
    let text = TokenMetadataInitializeParams {
        name: "name",
        symbol: "SYM",
        uri: "uri",
    };
    let Ok(ours) = with_token_metadata_setup_data(text, |data| Ok(data.to_vec())) else {
        panic!("the data was not built");
    };
    assert_matches(
        metadata::initialize(
            &program,
            &account,
            &authority,
            &mint,
            &authority,
            "name".into(),
            "SYM".into(),
            "uri".into(),
        ),
        &ours,
        &TOKEN_METADATA_ROLES,
    );
    for (field, official_field) in [
        (Field::Name, OfficialField::Name),
        (Field::Symbol, OfficialField::Symbol),
        (Field::Uri, OfficialField::Uri),
        (Field::Key("extra"), OfficialField::Key("extra".into())),
    ] {
        let Ok(ours) = with_token_metadata_field_data(field, "value", |data| Ok(data.to_vec()))
        else {
            panic!("the data was not built");
        };
        let value = "value".into();
        assert_matches(
            metadata::update_field(&program, &account, &authority, official_field, value),
            &ours,
            &AUTHORIZED,
        );
    }
    for idempotent in [false, true] {
        let Ok(ours) = with_token_metadata_key_data(idempotent, "extra", |data| Ok(data.to_vec()))
        else {
            panic!("the data was not built");
        };
        let key = "extra".into();
        assert_matches(
            metadata::remove_key(&program, &account, &authority, key, idempotent),
            &ours,
            &AUTHORIZED,
        );
    }
    let Ok(ours) = token_metadata_authority_data(Some(&key(4))) else {
        panic!("no zero address");
    };
    let Ok(new_authority) = Some([4; 32].into()).try_into() else {
        panic!("a non-zero address");
    };
    assert_matches(
        metadata::update_authority(&program, &account, &authority, new_authority),
        &ours,
        &AUTHORIZED,
    );
    for (start, end) in [
        (None, None),
        (Some(1), None),
        (None, Some(2)),
        (Some(1), Some(2)),
    ] {
        let (ours, len) = token_metadata_emit_data(start, end);
        assert_matches(
            metadata::emit(&program, &account, start, end),
            &ours[..len],
            &TOKEN_METADATA_EMIT_ROLES,
        );
    }
}
