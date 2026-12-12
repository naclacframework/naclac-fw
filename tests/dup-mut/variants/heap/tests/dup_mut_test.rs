use naclac_client::*;
use dup_mut_borsh_client::{
    instructions::{
        build_check_read_only_dup, build_check_remaining_owner_rent, build_check_remaining_rules, build_init_vault_a, build_init_vault_b, build_init_vault_c,
        build_touch_boxed_vault, build_touch_pair_no_alias, build_touch_pair_with_alias,
        build_touch_remaining_vaults, build_touch_triple_partial_alias, CheckReadOnlyDupAccounts, CheckRemainingOwnerRentAccounts, CheckRemainingRulesAccounts,
        InitVaultAAccounts, InitVaultBAccounts, InitVaultCAccounts, TouchBoxedVaultAccounts,
        TouchPairNoAliasAccounts, TouchPairWithAliasAccounts, TouchRemainingVaultsAccounts,
        TouchTriplePartialAliasAccounts,
    },
    fetch_vault, get_vault_a_pda, get_vault_b_pda, get_vault_c_pda,
    types::PROGRAM_ID,
};

/// Asserts a transaction failed with exactly the given `Custom` error code
/// — not just "any error", the specific numeric `NaclacError` (framework
/// errors, 3000s) the failure actually produces. Mirrors
/// `tests/error-codes/programs/error_codes/tests/error_codes_test.rs`'s
/// helper of the same name and shape.
fn assert_custom_code(result: Result<NaclacTransactionMetadata, NaclacClientError>, expected: u32) {
    match result {
        Err(NaclacClientError::TransactionFailed {
            instruction_err: InstructionError::Custom(code),
            ..
        }) => {
            assert_eq!(code, expected, "wrong custom error code");
        }
        other => panic!("expected a Custom({expected}) transaction failure, got {other:?}"),
    }
}

fn setup() -> (NaclacProvider, Address, Address) {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (vault_a_pda, _bump) = get_vault_a_pda(&PROGRAM_ID);
    let (vault_b_pda, _bump) = get_vault_b_pda(&PROGRAM_ID);

    build_init_vault_a(
        &provider,
        PROGRAM_ID,
        InitVaultAAccounts {
            payer: provider.payer.address(),
            vault_a: vault_a_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault_a should succeed");

    build_init_vault_b(
        &provider,
        PROGRAM_ID,
        InitVaultBAccounts {
            payer: provider.payer.address(),
            vault_b: vault_b_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault_b should succeed");

    (provider, vault_a_pda, vault_b_pda)
}

/// Same as `setup()` but also creates a third, independent vault — needed
/// only by the 3-mut-slot partial-aliasing tests below.
fn setup_with_c() -> (NaclacProvider, Address, Address, Address) {
    let (provider, vault_a_pda, vault_b_pda) = setup();
    let (vault_c_pda, _bump) = get_vault_c_pda(&PROGRAM_ID);

    build_init_vault_c(
        &provider,
        PROGRAM_ID,
        InitVaultCAccounts {
            payer: provider.payer.address(),
            vault_c: vault_c_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault_c should succeed");

    (provider, vault_a_pda, vault_b_pda, vault_c_pda)
}

/// Baseline: two genuinely distinct mutable accounts, no aliasing involved
/// at all — confirms the guard doesn't false-positive on ordinary usage.
#[test]
fn distinct_accounts_are_accepted() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_touch_pair_no_alias(
        &provider,
        PROGRAM_ID,
        TouchPairNoAliasAccounts {
            a: vault_a_pda,
            b: vault_b_pda,
            trailing: vec![],
        },
    )
    .send_and_confirm();

    assert!(
        result.is_ok(),
        "two distinct mutable accounts should be accepted: {:?}",
        result.err()
    );
}

/// The actual regression case: the same account passed into two `mut`
/// slots with neither marked `unsafe(alias)` must be rejected by the
/// compile-time `MUT_MASK` / runtime `__duplicates` bitvec check in
/// accounts.rs's generated `load_and_validate` — not silently allowed to
/// double-mutate.
#[test]
fn duplicate_mutable_account_without_alias_is_rejected() {
    let (provider, vault_a_pda, _vault_b_pda) = setup();

    let result = build_touch_pair_no_alias(
        &provider,
        PROGRAM_ID,
        TouchPairNoAliasAccounts {
            a: vault_a_pda,
            b: vault_a_pda,
            trailing: vec![],
        },
    )
    .send_and_confirm();

    // The lowest collided `mut` slot is `a` (0):
    // 10000 + 0*100 + ConstraintDuplicateMutableAccount(25) = 10025.
    assert_custom_code(result, 10025);
}

/// The escape hatch: both fields marked `unsafe(alias)` should let the
/// caller pass the same account for both slots.
#[test]
fn duplicate_mutable_account_with_alias_is_accepted() {
    let (provider, vault_a_pda, _vault_b_pda) = setup();

    let result = build_touch_pair_with_alias(
        &provider,
        PROGRAM_ID,
        TouchPairWithAliasAccounts {
            a: vault_a_pda,
            b: vault_a_pda,
        },
    )
    .send_and_confirm();

    assert!(
        result.is_ok(),
        "unsafe(alias) on both fields should allow passing the same account twice: {:?}",
        result.err()
    );
}

/// 3-mut-slot pairwise case, positive path: `a`/`b` (both marked
/// `unsafe(alias)`) are passed the same address, while `c` (not marked
/// `alias`) is a genuinely distinct account. Confirms `c` doesn't
/// false-positive just because *some* duplicate exists elsewhere in the
/// same instruction — the runtime `__duplicates` bitvec only sets bits for
/// the indices that actually collided (`a`, `b`), and `c`'s own bit is
/// never touched, so `MUT_MASK & __duplicates` stays empty.
#[test]
fn three_mut_slots_accepts_when_only_the_aliased_pair_collides() {
    let (provider, vault_a_pda, _vault_b_pda, vault_c_pda) = setup_with_c();

    let result = build_touch_triple_partial_alias(
        &provider,
        PROGRAM_ID,
        TouchTriplePartialAliasAccounts {
            a: vault_a_pda,
            b: vault_a_pda,
            c: vault_c_pda,
        },
    )
    .send_and_confirm();

    assert!(
        result.is_ok(),
        "an aliased a/b pair plus a genuinely distinct c should be accepted: {:?}",
        result.err()
    );
}

/// 3-mut-slot pairwise case, negative path: `c` (not marked `alias`) is
/// given the *same* address as `a` (which IS marked `alias`). `unsafe(alias)`
/// is not transitively "this address may duplicate anywhere" — every slot
/// that ends up sharing an address must opt out individually. The
/// address-collision scan sets both `a`'s and `c`'s bitvec positions
/// regardless of either field's own annotation, and `c`'s bit is still in
/// `MUT_MASK` (mut, no alias), so the guard must still fire.
#[test]
fn three_mut_slots_rejects_when_the_non_aliased_slot_collides() {
    let (provider, vault_a_pda, vault_b_pda, _vault_c_pda) = setup_with_c();

    let result = build_touch_triple_partial_alias(
        &provider,
        PROGRAM_ID,
        TouchTriplePartialAliasAccounts {
            a: vault_a_pda,
            b: vault_b_pda,
            c: vault_a_pda,
        },
    )
    .send_and_confirm();

    // `a` is `alias`, so `c` (slot 2) is the only collided `mut` slot:
    // 10000 + 2*100 + ConstraintDuplicateMutableAccount(25) = 10225.
    assert_custom_code(result, 10225);
}

/// Appending an extra account in the transaction's trailing (non-declared)
/// slot whose address collides with a declared `mut`, non-alias field must
/// be rejected too, even though that extra account was never named in the
/// `Accounts` struct at all.
#[test]
fn duplicate_mutable_account_via_remaining_accounts_is_rejected() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_touch_pair_no_alias(
        &provider,
        PROGRAM_ID,
        TouchPairNoAliasAccounts {
            a: vault_a_pda,
            b: vault_b_pda,
            trailing: vec![],
        },
    )
    .remaining_accounts(vec![AccountMeta {
        address: vault_a_pda,
        is_signer: false,
        is_writable: false,
    }])
    .send_and_confirm();

    assert_custom_code(result, 10025);
}

/// `CheckReadOnlyDup` with every slot distinct, `program_repeat` holding the
/// executable System Program. Slots: `written` 0, `plain` 1, `repeat` 2,
/// `program_repeat` 3, `unmarked` 4.
fn distinct_read_only_accounts() -> CheckReadOnlyDupAccounts {
    CheckReadOnlyDupAccounts {
        written: Keypair::new().address(),
        plain: Keypair::new().address(),
        repeat: Keypair::new().address(),
        program_repeat: SYSTEM_PROGRAM_ID,
        unmarked: Keypair::new().address(),
        trailing: vec![],
    }
}

#[test]
fn distinct_read_only_accounts_are_accepted() {
    let (provider, _, _) = setup();
    build_check_read_only_dup(&provider, PROGRAM_ID, distinct_read_only_accounts())
        .send_and_confirm()
        .expect("distinct accounts must be accepted");
}

#[test]
fn a_dup_field_may_repeat_a_read_only_account() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.repeat = accounts.plain;
    build_check_read_only_dup(&provider, PROGRAM_ID, accounts)
        .send_and_confirm()
        .expect("a `dup` field must accept a repeated read-only account");
}

#[test]
fn a_dup_field_accepts_a_repeat_that_carries_its_required_flags() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.plain = SYSTEM_PROGRAM_ID;
    build_check_read_only_dup(&provider, PROGRAM_ID, accounts)
        .send_and_confirm()
        .expect("an executable repeat must satisfy `dup, executable`");
}

/// ConstraintExecutable(7) at `program_repeat`: 10000 + 3*100 + 7.
#[test]
fn a_dup_field_still_checks_the_flags_of_what_it_repeats() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.program_repeat = accounts.plain;
    let result = build_check_read_only_dup(&provider, PROGRAM_ID, accounts).send_and_confirm();
    assert_custom_code(result, 10307);
}

/// ConstraintDuplicateMutableAccount(25) at `written`: 10000 + 0*100 + 25.
#[test]
fn a_dup_field_may_not_repeat_a_mutable_account() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.repeat = accounts.written;
    let result = build_check_read_only_dup(&provider, PROGRAM_ID, accounts).send_and_confirm();
    assert_custom_code(result, 10025);
}

/// ConstraintDuplicateAccount(34) at `unmarked`: 10000 + 4*100 + 34.
#[test]
fn an_unmarked_field_may_not_repeat_a_read_only_account() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.unmarked = accounts.plain;
    let result = build_check_read_only_dup(&provider, PROGRAM_ID, accounts).send_and_confirm();
    assert_custom_code(result, 10434);
}

#[test]
fn an_unmarked_repeat_is_rejected_after_a_dup_field_accepted_the_same_account() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.repeat = accounts.plain;
    accounts.unmarked = accounts.plain;
    let result = build_check_read_only_dup(&provider, PROGRAM_ID, accounts).send_and_confirm();
    assert_custom_code(result, 10434);
}

#[test]
fn a_repeated_mutable_account_is_reported_as_mutable_on_an_unmarked_field() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.unmarked = accounts.written;
    let result = build_check_read_only_dup(&provider, PROGRAM_ID, accounts).send_and_confirm();
    assert_custom_code(result, 10025);
}

#[test]
fn a_trailing_account_may_repeat_a_read_only_account() {
    let (provider, _, _) = setup();
    let accounts = distinct_read_only_accounts();
    let plain = accounts.plain;
    build_check_read_only_dup(&provider, PROGRAM_ID, accounts)
        .remaining_accounts(vec![AccountMeta {
            address: plain,
            is_signer: false,
            is_writable: false,
        }])
        .send_and_confirm()
        .expect("a trailing repeat of a read-only account must be accepted");
}

#[test]
fn a_trailing_repeat_of_a_mutable_account_is_rejected_after_an_inline_dup() {
    let (provider, _, _) = setup();
    let mut accounts = distinct_read_only_accounts();
    accounts.repeat = accounts.plain;
    let written = accounts.written;
    let result = build_check_read_only_dup(&provider, PROGRAM_ID, accounts)
        .remaining_accounts(vec![AccountMeta {
            address: written,
            is_signer: false,
            is_writable: false,
        }])
        .send_and_confirm();
    assert_custom_code(result, 10025);
}

/// `Box<Account<T>>` coverage: no test program in this repo boxes any
/// account field before this. Confirms the blanket impls added for
/// `Box<T>` in `core/src/wrappers/mod.rs` (`NaclacAccount`, `Owner`,
/// `ToAddress`, `AsRefByteSlice`, `ToUncheckedAccount`/`ToUncheckedAccounts`,
/// `ToCpiHandle`/`ToCpiHandleMut`) make a boxed field load, validate, and
/// mutate identically to a bare `Account<T>` field — the same `vault_a` PDA
/// this file already exercises unboxed via `touch_pair_no_alias` is used
/// here through the boxed `target` field instead, so the only variable is
/// the box itself.
#[test]
fn boxed_account_field_loads_and_mutates_like_an_unboxed_one() {
    let (provider, vault_a_pda, _vault_b_pda) = setup();

    let before = fetch_vault(&provider, &vault_a_pda).expect("vault_a should exist after setup");

    let result = build_touch_boxed_vault(
        &provider,
        PROGRAM_ID,
        TouchBoxedVaultAccounts { target: vault_a_pda },
    )
    .send_and_confirm();

    assert!(
        result.is_ok(),
        "a Box<Account<Vault>> field should load and validate exactly like an unboxed one: {:?}",
        result.err()
    );

    let after = fetch_vault(&provider, &vault_a_pda).expect("vault_a should still exist");
    assert_eq!(
        after.balance,
        before.balance + 1,
        "the boxed field's DerefMut must genuinely persist the mutation back to the account"
    );
}

/// `count` trailing read-only entries, all the same account (the system
/// program), so the instruction carries many entries but few unique accounts.
fn trailing_entries(count: usize) -> Vec<AccountMeta> {
    (0..count)
        .map(|_| AccountMeta {
            address: Address::default(),
            is_signer: false,
            is_writable: false,
        })
        .collect()
}

/// Exactly 255 account entries (2 declared + 253 trailing) is the most one
/// instruction can carry, and must be accepted.
#[test]
fn exactly_255_account_entries_are_accepted() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_touch_pair_no_alias(
        &provider,
        PROGRAM_ID,
        TouchPairNoAliasAccounts {
            a: vault_a_pda,
            b: vault_b_pda,
            trailing: trailing_entries(253),
        },
    )
    .send_and_confirm();

    assert!(
        result.is_ok(),
        "255 account entries should be accepted: {:?}",
        result.err()
    );
}

/// 256 account entries never succeed: the runtime refuses the instruction
/// before the program runs.
#[test]
fn more_than_255_account_entries_never_succeed() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_touch_pair_no_alias(
        &provider,
        PROGRAM_ID,
        TouchPairNoAliasAccounts {
            a: vault_a_pda,
            b: vault_b_pda,
            trailing: vec![],
        },
    )
    .remaining_accounts(trailing_entries(254))
    .send_and_confirm();

    assert!(result.is_err());
}

/// An accounts struct with no `Remaining` field takes exactly its declared
/// accounts: one more is `TooManyAccountEntries` at index 0.
#[test]
fn a_trailing_account_is_rejected_when_the_struct_declares_no_remaining_field() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_touch_pair_with_alias(
        &provider,
        PROGRAM_ID,
        TouchPairWithAliasAccounts {
            a: vault_a_pda,
            b: vault_b_pda,
        },
    )
    .remaining_accounts(trailing_entries(1))
    .send_and_confirm();

    assert_custom_code(result, 10031);
}

fn vault_balance(provider: &NaclacProvider, vault: &Address) -> u64 {
    let data = provider
        .get_account(vault)
        .expect("the vault should exist")
        .data;
    u64::from_le_bytes(data[8..16].try_into().expect("a vault holds a u64 balance"))
}

/// A writable account passed as a typed `Remaining<Account<Vault>>` item is
/// loaded as a vault and its write is stored.
#[test]
fn a_typed_remaining_vault_is_loaded_and_written() {
    let (provider, vault_a_pda, vault_b_pda) = setup();
    let before_a = vault_balance(&provider, &vault_a_pda);
    let before_b = vault_balance(&provider, &vault_b_pda);

    build_touch_remaining_vaults(
        &provider,
        PROGRAM_ID,
        TouchRemainingVaultsAccounts {
            first: vault_a_pda,
            rest: vec![AccountMeta {
                address: vault_b_pda,
                is_signer: false,
                is_writable: false,
            }],
        },
    )
    .send_and_confirm()
    .expect("a vault must load as a typed remaining account, sent writable by the client");

    assert_eq!(vault_balance(&provider, &vault_a_pda), before_a + 1);
    assert_eq!(vault_balance(&provider, &vault_b_pda), before_b + 1);
}

/// A typed item must be owned by this program, whatever its data holds:
/// 10000 + 1*100 + ConstraintOwner(4), slot 1 being the first remaining account.
#[test]
fn a_typed_remaining_account_owned_by_another_program_is_rejected() {
    let (provider, vault_a_pda, _) = setup();
    let payer = provider.payer.address();

    let result = build_touch_remaining_vaults(
        &provider,
        PROGRAM_ID,
        TouchRemainingVaultsAccounts { first: vault_a_pda, rest: vec![] },
    )
    .remaining_accounts(vec![AccountMeta {
        address: payer,
        is_signer: false,
        is_writable: true,
    }])
    .send_and_confirm();

    assert_custom_code(result, 10104);
}

/// `#[account(mut)]` on the field needs every item writable:
/// 10000 + 1*100 + ConstraintMut(1).
#[test]
fn a_read_only_typed_remaining_account_is_rejected_when_the_field_is_mut() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_touch_remaining_vaults(
        &provider,
        PROGRAM_ID,
        TouchRemainingVaultsAccounts { first: vault_a_pda, rest: vec![] },
    )
    .remaining_accounts(vec![AccountMeta {
        address: vault_b_pda,
        is_signer: false,
        is_writable: false,
    }])
    .send_and_confirm();

    assert_custom_code(result, 10101);
}

/// `signer` and `owner` on a `Remaining` field: the fee payer signs and is
/// owned by the system program, so it passes both.
#[test]
fn a_signing_system_owned_remaining_account_passes_the_rules() {
    let (provider, vault_a_pda, _) = setup();
    let payer = provider.payer.address();

    build_check_remaining_rules(
        &provider,
        PROGRAM_ID,
        CheckRemainingRulesAccounts { first: vault_a_pda, rest: vec![] },
    )
    .remaining_accounts(vec![AccountMeta {
        address: payer,
        is_signer: true,
        is_writable: true,
    }])
    .send_and_confirm()
    .expect("a signing system-owned account must pass the rules");
}

/// A remaining account that did not sign fails the `signer` rule:
/// 10000 + 1*100 + ConstraintSigner(2).
#[test]
fn a_remaining_account_that_did_not_sign_is_rejected_by_the_signer_rule() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_check_remaining_rules(
        &provider,
        PROGRAM_ID,
        CheckRemainingRulesAccounts { first: vault_a_pda, rest: vec![] },
    )
    .remaining_accounts(vec![AccountMeta {
        address: vault_b_pda,
        is_signer: false,
        is_writable: false,
    }])
    .send_and_confirm();

    assert_custom_code(result, 10102);
}

/// A system-owned account holding the rent-exempt minimum passes `owner` and
/// `rent_exempt`: the fee payer.
#[test]
fn a_system_owned_rent_exempt_remaining_account_passes() {
    let (provider, vault_a_pda, _) = setup();
    let payer = provider.payer.address();

    build_check_remaining_owner_rent(
        &provider,
        PROGRAM_ID,
        CheckRemainingOwnerRentAccounts { first: vault_a_pda, rest: vec![] },
    )
    .remaining_accounts(vec![AccountMeta {
        address: payer,
        is_signer: false,
        is_writable: false,
    }])
    .send_and_confirm()
    .expect("a system-owned, rent-exempt account must pass");
}

/// A vault is rent-exempt but owned by this program, not the system program:
/// 10000 + 1*100 + ConstraintOwner(4).
#[test]
fn a_remaining_account_with_the_wrong_owner_is_rejected_by_the_owner_rule() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_check_remaining_owner_rent(
        &provider,
        PROGRAM_ID,
        CheckRemainingOwnerRentAccounts { first: vault_a_pda, rest: vec![] },
    )
    .remaining_accounts(vec![AccountMeta {
        address: vault_b_pda,
        is_signer: false,
        is_writable: false,
    }])
    .send_and_confirm();

    assert_custom_code(result, 10104);
}

/// An address nothing ever funded is owned by the system program, so it passes
/// `owner`, but holds no lamports: 10000 + 1*100 + ConstraintRentExempt(5).
#[test]
fn an_unfunded_remaining_account_is_rejected_by_the_rent_exempt_rule() {
    let (provider, vault_a_pda, _) = setup();

    let result = build_check_remaining_owner_rent(
        &provider,
        PROGRAM_ID,
        CheckRemainingOwnerRentAccounts { first: vault_a_pda, rest: vec![] },
    )
    .remaining_accounts(vec![AccountMeta {
        address: Keypair::new().address(),
        is_signer: false,
        is_writable: false,
    }])
    .send_and_confirm();

    assert_custom_code(result, 10105);
}

/// The generated client refuses more remaining accounts than the program
/// takes (253 after two declared accounts) before it sends anything.
#[test]
fn the_client_rejects_more_remaining_accounts_than_the_program_takes() {
    let (provider, vault_a_pda, vault_b_pda) = setup();

    let result = build_touch_pair_no_alias(
        &provider,
        PROGRAM_ID,
        TouchPairNoAliasAccounts {
            a: vault_a_pda,
            b: vault_b_pda,
            trailing: trailing_entries(254),
        },
    )
    .send_and_confirm();

    match result {
        Err(NaclacClientError::SerializationError(message)) => assert!(
            message.contains("`trailing` has 254 accounts, but the program accepts at most 253"),
            "{message}"
        ),
        other => panic!("expected the client's own limit error, got {other:?}"),
    }
}

/// A `mut` list may not repeat an account: two entries for one vault are
/// `ConstraintDuplicateMutableAccount` at the first list slot, 10000 + 1*100 + 25.
#[test]
fn a_mut_remaining_list_may_not_repeat_an_account() {
    let (provider, vault_a_pda, vault_b_pda) = setup();
    let vault_b = AccountMeta {
        address: vault_b_pda,
        is_signer: false,
        is_writable: true,
    };

    let result = build_touch_remaining_vaults(
        &provider,
        PROGRAM_ID,
        TouchRemainingVaultsAccounts {
            first: vault_a_pda,
            rest: vec![vault_b.clone(), vault_b],
        },
    )
    .send_and_confirm();

    assert_custom_code(result, 10125);
}

/// A repeat that involves a `mut` list item is rejected whichever account it
/// repeats, a declared one included: the declared slot 0 is the lowest involved.
#[test]
fn a_mut_remaining_item_may_not_repeat_a_declared_account() {
    let (provider, vault_a_pda, _) = setup();

    let result = build_touch_remaining_vaults(
        &provider,
        PROGRAM_ID,
        TouchRemainingVaultsAccounts {
            first: vault_a_pda,
            rest: vec![AccountMeta {
                address: vault_a_pda,
                is_signer: false,
                is_writable: true,
            }],
        },
    )
    .send_and_confirm();

    assert_custom_code(result, 10025);
}
