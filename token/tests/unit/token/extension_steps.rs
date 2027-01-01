//! Unit tests for `src/token/batch/extension_steps.rs`: every step against the official builder of
//! its instruction.

use {
    super::{super::cover::Whole, *},
    crate::{
        prelude::ProgramError,
        test_support::{account, key},
    },
    alloc::{string::String, vec::Vec},
    solana_instruction::Instruction,
    spl_token_2022_interface::{
        extension::{
            default_account_state, group_member_pointer, group_pointer, interest_bearing_mint,
            metadata_pointer, pausable, permissioned_burn, scaled_ui_amount, transfer_fee,
            transfer_hook,
        },
        instruction,
        state::AccountState,
        ID,
    },
    spl_token_group_interface::instruction as group,
    spl_token_metadata_interface::instruction as metadata,
};

fn handle(seed: u8) -> CpiHandle<'static> {
    CpiHandle::new(account(key(seed), key(9), &[]))
}

fn handle_mut(seed: u8) -> CpiHandleMut<'static> {
    CpiHandleMut::new(account(key(seed), key(9), &[]))
}

fn data_of<S: BatchSteps>(step: &S) -> Result<Vec<u8>> {
    let mut room = Vec::with_capacity(S::DATA_LEN);
    let mut data = Bytes::new(room.spare_capacity_mut());
    step.write_data(&mut data)?;
    Ok(data.written().to_vec())
}

/// Asserts that `step` is written as `official`, in at most the room a batch reserves for it.
fn assert_step<S: BatchSteps>(step: S, official: Instruction) {
    const { assert!(S::TOKEN_2022_ONLY) };
    let Ok(data) = data_of(&step) else {
        panic!("the step was not written");
    };
    assert!(usize::from(data[0]) == official.accounts.len());
    assert!(usize::from(data[1]) == data.len() - 2);
    assert!(data[2..] == official.data[..]);
    assert!(data.len() <= S::DATA_LEN);

    let mut metas = Vec::with_capacity(S::ACCOUNTS);
    let mut infos = Vec::with_capacity(S::ACCOUNTS);
    let mut accounts = CpiList::new(metas.spare_capacity_mut(), infos.spare_capacity_mut());
    let start = Place {
        index: 0,
        is_certain: true,
    };
    let Ok(()) = step.write_accounts(start, &Whole(&step), &mut accounts) else {
        panic!("the accounts were not written");
    };
    let written: Vec<_> = accounts
        .sent()
        .map(|(address, is_writable, is_signer)| (address.to_bytes(), is_signer, is_writable))
        .collect();
    let expected: Vec<_> = official
        .accounts
        .iter()
        .map(|meta| (meta.pubkey.to_bytes(), meta.is_signer, meta.is_writable))
        .collect();
    assert!(written == expected);
}

/// `assert_step` for the builders that validate their arguments.
fn assert_built<S: BatchSteps, E>(step: S, official: core::result::Result<Instruction, E>) {
    let Ok(official) = official else {
        panic!("the official builder accepts these arguments");
    };
    assert_step(step, official);
}

#[test]
fn the_steps_with_authorities_are_the_official_instructions() {
    let id = [1u8; 32].into();
    let mint = &handle_mut(1);
    for seed in [Some(2), None] {
        let ours = seed.map(key);
        let authority = ours.as_ref();
        let official = seed.map(|seed| [seed; 32].into());

        assert_built(
            InitializeTransferFeeConfigStep {
                mint,
                transfer_fee_config_authority: authority,
                withdraw_withheld_authority: authority,
                transfer_fee_basis_points: 250,
                maximum_fee: 9_000,
            },
            transfer_fee::instruction::initialize_transfer_fee_config(
                &ID,
                &id,
                official.as_ref(),
                official.as_ref(),
                250,
                9_000,
            ),
        );
        assert_built(
            InitializeMintCloseAuthorityStep {
                mint,
                close_authority: authority,
            },
            instruction::initialize_mint_close_authority(&ID, &id, official.as_ref()),
        );
        assert_built(
            InitializeInterestBearingMintStep {
                mint,
                rate_authority: authority,
                rate: -5,
            },
            interest_bearing_mint::instruction::initialize(&ID, &id, official, -5),
        );
        assert_built(
            InitializeScaledUiAmountConfigStep {
                mint,
                authority,
                multiplier: 1.5,
            },
            scaled_ui_amount::instruction::initialize(&ID, &id, official, 1.5),
        );
    }
}

#[test]
fn the_pointer_steps_are_the_official_instructions() {
    let id = [1u8; 32].into();
    let mint = &handle_mut(1);
    let (first, second) = (key(2), key(3));
    let (authority, address) = (Some(&first), Some(&second));
    let official_authority = Some([2u8; 32].into());
    let official_address = Some([3u8; 32].into());
    assert_built(
        InitializeTransferHookStep {
            mint,
            authority,
            hook_program_id: address,
        },
        transfer_hook::instruction::initialize(&ID, &id, official_authority, official_address),
    );
    assert_built(
        InitializeMetadataPointerStep {
            mint,
            authority,
            metadata_address: address,
        },
        metadata_pointer::instruction::initialize(&ID, &id, official_authority, official_address),
    );
    assert_built(
        InitializeGroupPointerStep {
            mint,
            authority,
            group_address: address,
        },
        group_pointer::instruction::initialize(&ID, &id, official_authority, official_address),
    );
    assert_built(
        InitializeGroupMemberPointerStep {
            mint,
            authority,
            member_address: address,
        },
        group_member_pointer::instruction::initialize(
            &ID,
            &id,
            official_authority,
            official_address,
        ),
    );
}

#[test]
fn the_steps_with_a_fixed_shape_are_the_official_instructions() {
    let id = [1u8; 32].into();
    let second = [2u8; 32].into();
    let mint = &handle_mut(1);
    let authority = &key(2);
    assert_built(
        InitializeDefaultAccountStateStep { mint, state: 2 },
        default_account_state::instruction::initialize_default_account_state(
            &ID,
            &id,
            &AccountState::Frozen,
        ),
    );
    assert_built(
        InitializeNonTransferableMintStep { mint },
        instruction::initialize_non_transferable_mint(&ID, &id),
    );
    assert_built(
        InitializePermanentDelegateStep {
            mint,
            delegate: authority,
        },
        instruction::initialize_permanent_delegate(&ID, &id, &second),
    );
    assert_built(
        InitializePausableConfigStep { mint, authority },
        pausable::instruction::initialize(&ID, &id, &second),
    );
    assert_built(
        InitializePermissionedBurnStep { mint, authority },
        permissioned_burn::instruction::initialize(&ID, &id, &second),
    );
    assert_built(
        InitializeImmutableOwnerStep { account: mint },
        instruction::initialize_immutable_owner(&ID, &id),
    );
}

#[test]
fn the_metadata_steps_are_the_official_instructions() {
    let program = ID.to_bytes().into();
    let [first, second, third, fourth] = [1u8, 2, 3, 4].map(|seed| [seed; 32].into());
    assert_step(
        InitializeTokenMetadataStep {
            metadata: &handle_mut(1),
            update_authority: &handle(2),
            mint: &handle(3),
            mint_authority: &handle(4),
            name: "name",
            symbol: "SYM",
            uri: "uri",
        },
        metadata::initialize(
            &program,
            &first,
            &second,
            &third,
            &fourth,
            "name".into(),
            "SYM".into(),
            "uri".into(),
        ),
    );
    let Ok(official) = Some([3; 32].into()).try_into() else {
        panic!("a non-zero address");
    };
    for (new_authority, official) in [(Some(&key(3)), official), (None, Default::default())] {
        assert_step(
            UpdateTokenMetadataAuthorityStep {
                metadata: &handle_mut(1),
                current_authority: &handle(2),
                new_authority,
            },
            metadata::update_authority(&program, &first, &second, official),
        );
    }
}

#[test]
fn the_group_steps_are_the_official_instructions() {
    let program = ID.to_bytes().into();
    let [first, second, third, fourth, fifth] = [1u8, 2, 3, 4, 5].map(|seed| [seed; 32].into());
    for seed in [Some(4), None] {
        let update_authority = seed.map(key);
        let official = seed.map(|seed| [seed; 32].into());
        assert_step(
            InitializeTokenGroupStep {
                group: &handle_mut(1),
                mint: &handle(2),
                mint_authority: &handle(3),
                update_authority: update_authority.as_ref(),
                max_size: 10,
            },
            group::initialize_group(&program, &first, &second, &third, official, 10),
        );
    }
    assert_step(
        InitializeTokenGroupMemberStep {
            member: &handle_mut(1),
            member_mint: &handle(2),
            member_mint_authority: &handle(3),
            group: &handle_mut(4),
            group_update_authority: &handle(5),
        },
        group::initialize_member(&program, &first, &second, &third, &fourth, &fifth),
    );
}

#[test]
fn metadata_text_over_the_limit_is_refused() {
    let step_with = |uri: &str| {
        data_of(&InitializeTokenMetadataStep {
            metadata: &handle_mut(1),
            update_authority: &handle(2),
            mint: &handle(3),
            mint_authority: &handle(4),
            name: "",
            symbol: "",
            uri,
        })
    };
    let longest = String::from_utf8(alloc::vec![b'a'; MAX_BATCH_METADATA_TEXT_LEN]).unwrap();
    assert!(step_with(&longest).unwrap().len() == 2 + MAX_STEP_DATA_LEN);
    let expected: ProgramError = NaclacError::CpiDataTooLarge.into();
    assert!(step_with(&(longest + "a")) == Err(expected));
}
