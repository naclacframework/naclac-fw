//! Every extension CPI method rejects a token program other than Token-2022, and reaches the CPI
//! with it. On pinocchio the CPI also fails when its accounts are passed out of order.

use {
    crate::{
        extensions::*,
        prelude::{
            Address, CpiHandle, CpiHandleMut, NaclacError, Result, UncheckedAccount,
            TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, program},
        wrappers::{Interface, Program, Token, Token2022, TokenInterface},
    },
    alloc::vec::Vec,
};

fn interface(id: Address) -> Interface<TokenInterface> {
    let info = program(id);
    let Ok(token_program) = Interface::<TokenInterface>::try_from(&info, TokenInterface::IDS, 0)
    else {
        panic!("a token program loads");
    };
    token_program
}

fn token_2022() -> Program<Token2022> {
    let info = program(TOKEN_2022_PROGRAM_ID);
    let Ok(token_program) = Program::<Token2022>::try_from(&info, &TOKEN_2022_PROGRAM_ID, 0) else {
        panic!("Token-2022 loads");
    };
    token_program
}

/// Runs `call` with the Token program, which it must reject, and then with Token-2022.
fn guarded(call: impl Fn(&Interface<TokenInterface>) -> Result<()>) {
    let wrong = interface(TOKEN_PROGRAM_ID);
    assert!(call(&wrong) == Err(NaclacError::ProgramIdMismatch.into()));
    assert!(call(&interface(TOKEN_2022_PROGRAM_ID)) == Ok(()));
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
    guarded(|p| p.initialize_default_account_state(writable(mint), 2));
    guarded(|p| p.initialize_group_member_pointer(writable(mint), Some(&a), Some(&b)));
    guarded(|p| p.initialize_group_pointer(writable(mint), Some(&a), Some(&b)));
    guarded(|p| p.initialize_interest_bearing_mint(writable(mint), Some(&a), 5));
    guarded(|p| p.initialize_metadata_pointer(writable(mint), Some(&a), Some(&b)));
    guarded(|p| p.initialize_metadata_pointer(writable(mint), None, None));
    guarded(|p| p.initialize_mint_close_authority(writable(mint), Some(&a)));
    guarded(|p| p.initialize_mint_close_authority(writable(mint), None));
    guarded(|p| p.initialize_non_transferable_mint(writable(mint)));
    guarded(|p| p.initialize_pausable_config(writable(mint), &a));
    guarded(|p| p.initialize_permanent_delegate(writable(mint), &a));
    guarded(|p| p.initialize_permissioned_burn(writable(mint), &a));
    guarded(|p| p.initialize_scaled_ui_amount_config(writable(mint), Some(&a), 1.5));
    guarded(|p| p.initialize_transfer_hook(writable(mint), Some(&a), Some(&b)));
    guarded(|p| p.initialize_transfer_fee_config(writable(mint), Some(&a), Some(&b), 1, 9));
    guarded(|p| p.initialize_transfer_fee_config(writable(mint), None, None, 100, 1_000));
}

#[test]
fn the_mint_updates_are_guarded() {
    let mint = info(1);
    let authority = info(2);
    let a = key(3);
    guarded(|p| p.update_default_account_state(writable(mint), readonly(authority), 1));
    guarded(|p| p.update_group_member_pointer(writable(mint), readonly(authority), Some(&a)));
    guarded(|p| p.update_group_pointer(writable(mint), readonly(authority), Some(&a)));
    guarded(|p| p.update_metadata_pointer(writable(mint), readonly(authority), Some(&a)));
    guarded(|p| p.update_interest_bearing_mint_rate(writable(mint), readonly(authority), 5));
    guarded(|p| p.pause_mint(writable(mint), readonly(authority)));
    guarded(|p| p.resume_mint(writable(mint), readonly(authority)));
    guarded(|p| p.transfer_hook_update(writable(mint), readonly(authority), Some(&a)));
    guarded(|p| p.set_transfer_fee(writable(mint), readonly(authority), 100, 1_000));
    guarded(|p| p.update_scaled_ui_amount_multiplier(writable(mint), readonly(authority), 2.0, 10));
    for new_authority in [Some(&a), None] {
        guarded(|p| {
            p.set_extension_authority(
                writable(mint),
                readonly(authority),
                ExtensionAuthorityType::CloseMint,
                new_authority,
            )
        });
    }
}

/// Stops compiling if `Program<Token>` gets the Token-2022 extension methods: the call to
/// `probe` would then match both implementations.
#[test]
fn the_token_program_type_has_no_extension_methods() {
    trait Probe<A> {
        fn probe() {}
    }
    impl<T> Probe<()> for T {}
    impl<T: Token2022Program> Probe<u8> for T {}
    <Program<Token> as Probe<_>>::probe();
}

#[test]
fn the_token_account_helpers_are_guarded() {
    let tokens = info(1);
    let owner = info(2);
    guarded(|p| p.initialize_immutable_owner(writable(tokens)));
    guarded(|p| p.enable_required_memo_transfers(writable(tokens), readonly(owner)));
    guarded(|p| p.disable_required_memo_transfers(writable(tokens), readonly(owner)));
}

#[test]
fn reallocate_is_guarded_and_refuses_more_types_than_exist() {
    let tokens = info(1);
    let payer = info(2);
    let system = info(3);
    let owner = info(4);
    let types = [AccountExtensionType::MemoTransfer; 5];
    guarded(|p| {
        p.reallocate(
            writable(tokens),
            writable(payer),
            readonly(system),
            readonly(owner),
            &types[..4],
        )
    });
    let result = token_2022().reallocate(
        writable(tokens),
        writable(payer),
        readonly(system),
        readonly(owner),
        &types,
    );
    assert!(result == Err(NaclacError::InvalidInstructionData.into()));
}

#[test]
fn the_burn_and_fee_transfers_are_guarded() {
    let source = info(1);
    let mint = info(2);
    let destination = info(3);
    let authority = info(4);
    let burn_authority = info(5);
    guarded(|p| {
        p.permissioned_burn(
            writable(source),
            writable(mint),
            readonly(burn_authority),
            readonly(authority),
            5,
        )
    });
    guarded(|p| {
        p.permissioned_burn_checked(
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
        p.transfer_checked_with_fee(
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
        p.withdraw_withheld_tokens_from_mint(
            writable(mint),
            writable(destination),
            readonly(authority),
        )
    });
    for count in [0, 1, MAX_TRANSFER_FEE_SOURCE_ACCOUNTS] {
        let sources = &handles[..count];
        guarded(|p| p.harvest_withheld_tokens_to_mint(writable(mint), sources));
        guarded(|p| {
            p.withdraw_withheld_tokens_from_accounts(
                readonly(mint),
                writable(destination),
                readonly(authority),
                sources,
            )
        });
    }

    let p = token_2022();
    assert!(
        p.harvest_withheld_tokens_to_mint(writable(mint), &handles)
            == Err(NaclacError::TooManyExtraAccounts.into())
    );
    let withdrawn = p.withdraw_withheld_tokens_from_accounts(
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
    let token_program = token_2022();
    let refused: Result<()> = Err(NaclacError::InvalidInstructionData.into());
    let initialized = token_program.initialize_token_group(
        writable(account),
        readonly(account),
        readonly(account),
        Some(&zero),
        10,
    );
    assert!(initialized == refused);
    let updated = token_program.update_token_group_authority(
        writable(account),
        readonly(account),
        Some(&zero),
    );
    assert!(updated == refused);
    let updated = token_program.update_token_metadata_authority(
        writable(account),
        readonly(account),
        Some(&zero),
    );
    assert!(updated == refused);
}

#[test]
fn the_zero_address_is_refused_where_zeros_mean_none() {
    let mint = info(1);
    let authority = info(2);
    let zero = key(0);
    let a = key(3);
    let p = token_2022();
    let refused: Result<()> = Err(NaclacError::InvalidInstructionData.into());
    for (first, second) in [(&zero, &a), (&a, &zero)] {
        let pointers = [
            p.initialize_group_member_pointer(writable(mint), Some(first), Some(second)),
            p.initialize_group_pointer(writable(mint), Some(first), Some(second)),
            p.initialize_metadata_pointer(writable(mint), Some(first), Some(second)),
            p.initialize_transfer_hook(writable(mint), Some(first), Some(second)),
        ];
        assert!(pointers.iter().all(|result| *result == refused));
    }
    let others = [
        p.initialize_interest_bearing_mint(writable(mint), Some(&zero), 5),
        p.initialize_scaled_ui_amount_config(writable(mint), Some(&zero), 1.5),
        p.update_group_member_pointer(writable(mint), readonly(authority), Some(&zero)),
        p.update_group_pointer(writable(mint), readonly(authority), Some(&zero)),
        p.update_metadata_pointer(writable(mint), readonly(authority), Some(&zero)),
        p.transfer_hook_update(writable(mint), readonly(authority), Some(&zero)),
    ];
    assert!(others.iter().all(|result| *result == refused));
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
        p.initialize_token_group(
            writable(group),
            readonly(mint),
            readonly(mint_authority),
            Some(&a),
            10,
        )
    });
    guarded(|p| p.update_token_group_max_size(writable(group), readonly(authority), 20));
    guarded(|p| p.update_token_group_authority(writable(group), readonly(authority), Some(&a)));
    guarded(|p| p.update_token_group_authority(writable(group), readonly(authority), None));
    guarded(|p| {
        let accounts = TokenGroupMemberInitializeAccounts {
            member: writable(member),
            member_mint: readonly(mint),
            member_mint_authority: readonly(mint_authority),
            group: writable(group),
            group_update_authority: readonly(authority),
        };
        p.initialize_token_group_member(accounts)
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
            name: "name",
            symbol: "SYM",
            uri: "uri",
        };
        p.initialize_token_metadata(
            writable(metadata),
            readonly(authority),
            readonly(mint),
            readonly(mint_authority),
            params,
        )
    });
    guarded(|p| {
        p.update_token_metadata_field(
            writable(metadata),
            readonly(authority),
            Field::Name,
            "value",
        )
    });
    guarded(|p| p.remove_token_metadata_key(writable(metadata), readonly(authority), "key", true));
    guarded(|p| {
        p.update_token_metadata_authority(writable(metadata), readonly(authority), Some(&a))
    });
    guarded(|p| p.update_token_metadata_authority(writable(metadata), readonly(authority), None));
    guarded(|p| p.emit_token_metadata(readonly(metadata), None, Some(10)));
}

#[test]
fn every_signed_method_runs() {
    let mint = info(1);
    let source = info(2);
    let destination = info(3);
    let authority = info(4);
    let second = info(5);
    let a = key(6);
    let p = token_2022();
    let fee = TransferCheckedWithFeeParams {
        amount: 100,
        decimals: 6,
        fee: 1,
    };
    let burn = PermissionedBurnCheckedParams {
        amount: 5,
        decimals: 6,
    };
    let metadata = TokenMetadataInitializeParams {
        name: "name",
        symbol: "SYM",
        uri: "uri",
    };
    let member = TokenGroupMemberInitializeAccounts {
        member: writable(destination),
        member_mint: readonly(mint),
        member_mint_authority: readonly(authority),
        group: writable(source),
        group_update_authority: readonly(second),
    };
    let results = [
        p.update_default_account_state_signed(writable(mint), readonly(authority), 1, &[]),
        p.update_group_member_pointer_signed(writable(mint), readonly(authority), Some(&a), &[]),
        p.update_group_pointer_signed(writable(mint), readonly(authority), Some(&a), &[]),
        p.update_metadata_pointer_signed(writable(mint), readonly(authority), Some(&a), &[]),
        p.update_interest_bearing_mint_rate_signed(writable(mint), readonly(authority), 5, &[]),
        p.update_scaled_ui_amount_multiplier_signed(
            writable(mint),
            readonly(authority),
            2.0,
            10,
            &[],
        ),
        p.transfer_hook_update_signed(writable(mint), readonly(authority), Some(&a), &[]),
        p.pause_mint_signed(writable(mint), readonly(authority), &[]),
        p.resume_mint_signed(writable(mint), readonly(authority), &[]),
        p.set_extension_authority_signed(
            writable(mint),
            readonly(authority),
            ExtensionAuthorityType::Pause,
            None,
            &[],
        ),
        p.reallocate_signed(
            writable(source),
            writable(second),
            readonly(mint),
            readonly(authority),
            &[AccountExtensionType::CpiGuard],
            &[],
        ),
        p.enable_required_memo_transfers_signed(writable(source), readonly(authority), &[]),
        p.disable_required_memo_transfers_signed(writable(source), readonly(authority), &[]),
        p.permissioned_burn_signed(
            writable(source),
            writable(mint),
            readonly(second),
            readonly(authority),
            5,
            &[],
        ),
        p.permissioned_burn_checked_signed(
            writable(source),
            writable(mint),
            readonly(second),
            readonly(authority),
            burn,
            &[],
        ),
        p.set_transfer_fee_signed(writable(mint), readonly(authority), 100, 1_000, &[]),
        p.transfer_checked_with_fee_signed(
            writable(source),
            readonly(mint),
            writable(destination),
            readonly(authority),
            fee,
            &[],
        ),
        p.withdraw_withheld_tokens_from_mint_signed(
            writable(mint),
            writable(destination),
            readonly(authority),
            &[],
        ),
        p.withdraw_withheld_tokens_from_accounts_signed(
            readonly(mint),
            writable(destination),
            readonly(authority),
            &[],
            &[],
        ),
        p.initialize_token_group_signed(
            writable(source),
            readonly(mint),
            readonly(authority),
            Some(&a),
            10,
            &[],
        ),
        p.update_token_group_max_size_signed(writable(source), readonly(authority), 20, &[]),
        p.update_token_group_authority_signed(writable(source), readonly(authority), None, &[]),
        p.initialize_token_group_member_signed(member, &[]),
        p.initialize_token_metadata_signed(
            writable(mint),
            readonly(second),
            readonly(mint),
            readonly(authority),
            metadata,
            &[],
        ),
        p.update_token_metadata_field_signed(
            writable(mint),
            readonly(authority),
            Field::Name,
            "value",
            &[],
        ),
        p.remove_token_metadata_key_signed(writable(mint), readonly(authority), "key", true, &[]),
        p.update_token_metadata_authority_signed(writable(mint), readonly(authority), None, &[]),
    ];
    assert!(results.iter().all(|result| *result == Ok(())));
}

fn hook_transfer(extra_accounts: &[CpiHandle<'static>], program: Address) -> Result<()> {
    let accounts = TransferCheckedWithHookAccounts {
        from: writable(info(1)),
        mint: readonly(info(2)),
        to: writable(info(3)),
        authority: readonly(info(4)),
        extra_accounts,
    };
    interface(program).transfer_checked_with_hook(accounts, 1, 6)
}

#[test]
fn the_hook_transfer_rejects_another_program() {
    let result = hook_transfer(&[], TOKEN_PROGRAM_ID);
    assert!(result == Err(NaclacError::ProgramIdMismatch.into()));
}

#[test]
fn the_hook_transfer_takes_an_extra_account_the_program_is_holding() {
    let held = account(key(5), TOKEN_2022_PROGRAM_ID, &[1, 2, 3]);
    let data = held.try_borrow_mut_data();
    assert!(data.is_ok());
    assert!(hook_transfer(&[readonly(held)], TOKEN_2022_PROGRAM_ID) == Ok(()));
    drop(data);
}

#[test]
fn the_hook_transfer_takes_a_bounded_list_of_extra_accounts() {
    let extra = [readonly(info(5)); MAX_TRANSFER_HOOK_EXTRA_ACCOUNTS + 1];
    let at_the_limit = &extra[..MAX_TRANSFER_HOOK_EXTRA_ACCOUNTS];
    assert!(hook_transfer(at_the_limit, TOKEN_2022_PROGRAM_ID) == Ok(()));
    let over = hook_transfer(&extra, TOKEN_2022_PROGRAM_ID);
    assert!(over == Err(NaclacError::TooManyExtraAccounts.into()));
}
