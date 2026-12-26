//! Every extension CPI helper rejects a program other than Token-2022, and reaches the CPI with
//! it. On pinocchio the CPI also fails when its accounts are passed out of order.

use {
    crate::{
        extensions::*,
        prelude::{
            CpiHandle, CpiHandleMut, NaclacError, Result, UncheckedAccount, TOKEN_2022_PROGRAM_ID,
            TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, program},
    },
    alloc::vec::Vec,
};

/// Runs `call` with the Token program, which it must reject, and then with Token-2022.
fn guarded(call: impl Fn(CpiHandle<'_>) -> Result<()>) {
    let wrong = CpiHandle::new(program(TOKEN_PROGRAM_ID));
    assert!(call(wrong) == Err(NaclacError::ProgramIdMismatch.into()));
    assert!(call(CpiHandle::new(program(TOKEN_2022_PROGRAM_ID))) == Ok(()));
}

fn info(seed: u8) -> UncheckedAccount {
    account(key(seed), TOKEN_2022_PROGRAM_ID, &[])
}

fn readonly(info: UncheckedAccount) -> CpiHandle<'static> {
    CpiHandle::new(info)
}

fn writable(info: UncheckedAccount) -> CpiHandleMut<'static> {
    CpiHandleMut::new(info)
}

#[test]
fn the_mint_initializers_are_guarded() {
    let mint = info(1);
    let a = key(2);
    let b = key(3);
    guarded(|p| initialize_default_account_state(p, writable(mint), 2));
    guarded(|p| initialize_group_member_pointer(p, writable(mint), Some(&a), Some(&b)));
    guarded(|p| initialize_group_pointer(p, writable(mint), Some(&a), Some(&b)));
    guarded(|p| initialize_interest_bearing_mint(p, writable(mint), Some(&a), 5));
    guarded(|p| initialize_metadata_pointer(p, writable(mint), Some(&a), Some(&b)));
    guarded(|p| initialize_metadata_pointer(p, writable(mint), None, None));
    guarded(|p| initialize_mint_close_authority(p, writable(mint), Some(&a)));
    guarded(|p| initialize_mint_close_authority(p, writable(mint), None));
    guarded(|p| initialize_non_transferable_mint(p, writable(mint)));
    guarded(|p| initialize_pausable_config(p, writable(mint), &a));
    guarded(|p| initialize_permanent_delegate(p, writable(mint), &a));
    guarded(|p| initialize_permissioned_burn(p, writable(mint), &a));
    guarded(|p| initialize_scaled_ui_amount_config(p, writable(mint), Some(&a), 1.5));
    guarded(|p| initialize_transfer_hook(p, writable(mint), Some(&a), Some(&b)));
    guarded(|p| initialize_transfer_fee_config(p, writable(mint), Some(&a), Some(&b), 1, 9));
    guarded(|p| initialize_transfer_fee_config(p, writable(mint), None, None, 100, 1_000));
}

#[test]
fn the_mint_updates_are_guarded() {
    let mint = info(1);
    let authority = info(2);
    let a = key(3);
    guarded(|p| update_default_account_state(p, writable(mint), readonly(authority), 1));
    guarded(|p| update_group_member_pointer(p, writable(mint), readonly(authority), Some(&a)));
    guarded(|p| update_group_pointer(p, writable(mint), readonly(authority), Some(&a)));
    guarded(|p| update_metadata_pointer(p, writable(mint), readonly(authority), Some(&a)));
    guarded(|p| update_interest_bearing_mint_rate(p, writable(mint), readonly(authority), 5));
    guarded(|p| pause_mint(p, writable(mint), readonly(authority)));
    guarded(|p| resume_mint(p, writable(mint), readonly(authority)));
    guarded(|p| transfer_hook_update(p, writable(mint), readonly(authority), Some(&a)));
    guarded(|p| set_transfer_fee(p, writable(mint), readonly(authority), 100, 1_000));
    guarded(|p| {
        update_scaled_ui_amount_multiplier(p, writable(mint), readonly(authority), 2.0, 10)
    });
}

#[test]
fn the_token_account_helpers_are_guarded() {
    let tokens = info(1);
    let owner = info(2);
    guarded(|p| initialize_immutable_owner(p, writable(tokens)));
    guarded(|p| enable_required_memo_transfers(p, writable(tokens), readonly(owner)));
    guarded(|p| disable_required_memo_transfers(p, writable(tokens), readonly(owner)));
}

#[test]
fn the_burn_and_fee_transfers_are_guarded() {
    let source = info(1);
    let mint = info(2);
    let destination = info(3);
    let authority = info(4);
    let burn_authority = info(5);
    guarded(|p| {
        permissioned_burn(
            p,
            writable(source),
            writable(mint),
            readonly(burn_authority),
            readonly(authority),
            5,
        )
    });
    guarded(|p| {
        permissioned_burn_checked(
            p,
            writable(source),
            writable(mint),
            readonly(burn_authority),
            readonly(authority),
            5,
            6,
        )
    });
    let params = TransferCheckedWithFeeParams {
        amount: 100,
        decimals: 6,
        fee: 1,
    };
    guarded(|p| {
        transfer_checked_with_fee(
            p,
            writable(source),
            readonly(mint),
            writable(destination),
            readonly(authority),
            params,
        )
    });
}

#[test]
fn the_withheld_fee_helpers_are_guarded_and_take_up_to_the_source_limit() {
    let mint = info(1);
    let destination = info(2);
    let authority = info(3);
    let infos: Vec<UncheckedAccount> = (0..=MAX_TRANSFER_FEE_SOURCE_ACCOUNTS)
        .map(|i| info(10 + i as u8))
        .collect();
    let handles: Vec<CpiHandle<'_>> = infos.iter().map(|&info| readonly(info)).collect();

    guarded(|p| {
        withdraw_withheld_tokens_from_mint(
            p,
            writable(mint),
            writable(destination),
            readonly(authority),
        )
    });
    for count in [0, 1, MAX_TRANSFER_FEE_SOURCE_ACCOUNTS] {
        let sources = &handles[..count];
        guarded(|p| harvest_withheld_tokens_to_mint(p, writable(mint), sources));
        guarded(|p| {
            withdraw_withheld_tokens_from_accounts(
                p,
                readonly(mint),
                writable(destination),
                readonly(authority),
                sources,
            )
        });
    }

    let p = readonly(program(TOKEN_2022_PROGRAM_ID));
    assert!(
        harvest_withheld_tokens_to_mint(p, writable(mint), &handles)
            == Err(NaclacError::TooManyExtraAccounts.into())
    );
    let p = readonly(program(TOKEN_2022_PROGRAM_ID));
    let withdrawn = withdraw_withheld_tokens_from_accounts(
        p,
        readonly(mint),
        writable(destination),
        readonly(authority),
        &handles,
    );
    assert!(withdrawn == Err(NaclacError::TooManyExtraAccounts.into()));
}

#[test]
fn the_zero_address_is_refused_as_an_optional_authority() {
    let account = info(1);
    let zero = key(0);
    let token_2022 = readonly(program(TOKEN_2022_PROGRAM_ID));
    let refused: Result<()> = Err(NaclacError::InvalidInstructionData.into());
    let initialized = initialize_token_group(
        token_2022,
        writable(account),
        readonly(account),
        readonly(account),
        Some(&zero),
        10,
    );
    assert!(initialized == refused);
    let updated = update_token_group_authority(
        token_2022,
        writable(account),
        readonly(account),
        Some(&zero),
    );
    assert!(updated == refused);
    let updated = update_token_metadata_authority(
        token_2022,
        writable(account),
        readonly(account),
        Some(&zero),
    );
    assert!(updated == refused);
}

#[test]
fn the_group_helpers_are_guarded() {
    let group = info(1);
    let mint = info(2);
    let mint_authority = info(3);
    let authority = info(4);
    let member = info(5);
    let a = key(6);
    guarded(|p| {
        initialize_token_group(
            p,
            writable(group),
            readonly(mint),
            readonly(mint_authority),
            Some(&a),
            10,
        )
    });
    guarded(|p| update_token_group_max_size(p, writable(group), readonly(authority), 20));
    guarded(|p| update_token_group_authority(p, writable(group), readonly(authority), Some(&a)));
    guarded(|p| update_token_group_authority(p, writable(group), readonly(authority), None));
    guarded(|p| {
        let accounts = TokenGroupMemberInitializeAccounts {
            member: writable(member),
            member_mint: readonly(mint),
            member_mint_authority: readonly(mint_authority),
            group: writable(group),
            group_update_authority: readonly(authority),
        };
        initialize_token_group_member(p, accounts)
    });
}

#[test]
fn the_metadata_helpers_are_guarded() {
    let metadata = info(1);
    let mint = info(2);
    let mint_authority = info(3);
    let authority = info(4);
    let a = key(5);
    guarded(|p| {
        let params = TokenMetadataInitializeParams {
            name: "name".into(),
            symbol: "SYM".into(),
            uri: "uri".into(),
        };
        initialize_token_metadata(
            p,
            writable(metadata),
            readonly(authority),
            readonly(mint),
            readonly(mint_authority),
            params,
        )
    });
    guarded(|p| {
        update_token_metadata_field(
            p,
            writable(metadata),
            readonly(authority),
            Field::Name,
            "value".into(),
        )
    });
    guarded(|p| {
        let removed = "key".into();
        remove_token_metadata_key(p, writable(metadata), readonly(authority), removed, true)
    });
    guarded(|p| {
        update_token_metadata_authority(p, writable(metadata), readonly(authority), Some(&a))
    });
    guarded(|p| update_token_metadata_authority(p, writable(metadata), readonly(authority), None));
    guarded(|p| emit_token_metadata(p, readonly(metadata), None, Some(10)));
}

#[cfg(not(feature = "pinocchio"))]
#[test]
fn the_hook_transfer_rejects_another_program() {
    let accounts = TransferCheckedWithHookAccounts {
        program: readonly(program(TOKEN_PROGRAM_ID)),
        from: writable(info(1)),
        mint: readonly(info(2)),
        to: writable(info(3)),
        authority: readonly(info(4)),
        hook_program: readonly(info(5)),
        extra_accounts: &[],
    };
    let result = transfer_checked_with_hook(accounts, 1, 6);
    assert!(result == Err(NaclacError::ProgramIdMismatch.into()));
}
