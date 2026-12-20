use naclac_client::*;
use remaining_lab_borsh_client::{
    get_vault_a_pda, get_vault_b_pda,
    instructions::{
        build_check_first_vault_authority, build_check_vault_authority,
        build_touch_vaults_by_hand, CheckFirstVaultAuthorityAccounts,
        CheckVaultAuthorityAccounts, TouchVaultsByHandAccounts,
        build_check_executable_rule, build_check_owner_rent_rules, build_check_signer_rule,
        build_init_vault_a, build_init_vault_b, build_take_default, build_take_max,
        build_take_slots, build_touch_strict, build_touch_vaults, CheckExecutableRuleAccounts,
        CheckOwnerRentRulesAccounts, CheckSignerRuleAccounts, InitVaultAAccounts,
        InitVaultBAccounts, TakeDefaultAccounts, TakeMaxAccounts, TakeSlotsAccounts,
        TouchStrictAccounts, TouchVaultsAccounts,
    },
    types::PROGRAM_ID,
};

/// Asserts a transaction failed with exactly the given `Custom` error code.
fn assert_custom_code(result: Result<NaclacTransactionMetadata, NaclacClientError>, expected: u32) {
    match result {
        Err(NaclacClientError::TransactionFailed {
            instruction_err: InstructionError::Custom(code),
            ..
        }) => assert_eq!(code, expected, "wrong custom error code"),
        other => panic!("expected a Custom({expected}) transaction failure, got {other:?}"),
    }
}

fn setup() -> (NaclacProvider, Address, Address) {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (vault_a, _) = get_vault_a_pda(&PROGRAM_ID);
    let (vault_b, _) = get_vault_b_pda(&PROGRAM_ID);

    build_init_vault_a(
        &provider,
        PROGRAM_ID,
        InitVaultAAccounts {
            payer: provider.payer.address(),
            vault_a,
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
            vault_b,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault_b should succeed");

    (provider, vault_a, vault_b)
}

fn vault_balance(provider: &NaclacProvider, vault: &Address) -> u64 {
    let data = provider.get_account(vault).expect("the vault should exist").data;
    u64::from_le_bytes(data[8..16].try_into().expect("a vault holds a u64 balance"))
}

fn meta(address: Address, is_writable: bool) -> AccountMeta {
    AccountMeta {
        address,
        is_signer: false,
        is_writable,
    }
}

/// `count` read-only entries of one account, so an instruction carries many
/// entries but few unique accounts.
fn entries(count: usize) -> Vec<AccountMeta> {
    (0..count).map(|_| meta(Address::default(), false)).collect()
}

fn client_limit_message(result: Result<NaclacTransactionMetadata, NaclacClientError>) -> String {
    match result {
        Err(NaclacClientError::SerializationError(message)) => message,
        other => panic!("expected the client's own limit error, got {other:?}"),
    }
}

// ---- typed items: `#[account(mut)] Remaining<Account<Vault>>` ----

#[test]
fn a_typed_item_is_loaded_written_and_sent_writable_by_the_client() {
    let (provider, vault_a, vault_b) = setup();
    let (before_a, before_b) = (vault_balance(&provider, &vault_a), vault_balance(&provider, &vault_b));

    build_touch_vaults(
        &provider,
        PROGRAM_ID,
        TouchVaultsAccounts {
            first: vault_a,
            rest: vec![meta(vault_b, false)],
        },
    )
    .send_and_confirm()
    .expect("a vault passed read-only must be sent writable by the client and loaded");

    assert_eq!(vault_balance(&provider, &vault_a), before_a + 1);
    assert_eq!(vault_balance(&provider, &vault_b), before_b + 1);
}

/// 10000 + slot 1 * 100 + ConstraintOwner(4): the fee payer is not owned by
/// this program, whatever it holds.
#[test]
fn a_typed_item_owned_by_another_program_is_rejected() {
    let (provider, vault_a, _) = setup();
    let payer = provider.payer.address();

    let result = build_touch_vaults(
        &provider,
        PROGRAM_ID,
        TouchVaultsAccounts {
            first: vault_a,
            rest: vec![meta(payer, true)],
        },
    )
    .send_and_confirm();

    assert_custom_code(result, 10104);
}

/// The generic builder method bypasses the client's flags, so the program's own
/// check is reached: 10000 + 1*100 + ConstraintMut(1).
#[test]
fn a_read_only_item_that_reaches_the_program_is_rejected_by_mut() {
    let (provider, vault_a, vault_b) = setup();

    let result = build_touch_vaults(
        &provider,
        PROGRAM_ID,
        TouchVaultsAccounts {
            first: vault_a,
            rest: vec![],
        },
    )
    .remaining_accounts(vec![meta(vault_b, false)])
    .send_and_confirm();

    assert_custom_code(result, 10101);
}

/// 10000 + 1*100 + ConstraintDuplicateMutableAccount(25).
#[test]
fn a_mut_list_may_not_repeat_an_account() {
    let (provider, vault_a, vault_b) = setup();

    let result = build_touch_vaults(
        &provider,
        PROGRAM_ID,
        TouchVaultsAccounts {
            first: vault_a,
            rest: vec![meta(vault_b, true), meta(vault_b, true)],
        },
    )
    .send_and_confirm();

    assert_custom_code(result, 10125);
}

/// The lowest involved slot is the declared one: 10000 + 0*100 + 25.
#[test]
fn a_mut_list_item_may_not_repeat_a_declared_account() {
    let (provider, vault_a, _) = setup();

    let result = build_touch_vaults(
        &provider,
        PROGRAM_ID,
        TouchVaultsAccounts {
            first: vault_a,
            rest: vec![meta(vault_a, true)],
        },
    )
    .send_and_confirm();

    assert_custom_code(result, 10025);
}

// ---- how many: the default tier, `slots`, and the strict case ----

#[test]
fn the_default_tier_takes_62_after_two_declared_accounts_and_the_client_stops_the_63rd() {
    let (provider, vault_a, vault_b) = setup();
    let accounts = |count| TakeDefaultAccounts {
        a: vault_a,
        b: vault_b,
        rest: entries(count),
    };

    build_take_default(&provider, PROGRAM_ID, accounts(62))
        .send_and_confirm()
        .expect("62 remaining accounts fit the default 64");

    let message = client_limit_message(
        build_take_default(&provider, PROGRAM_ID, accounts(63)).send_and_confirm(),
    );
    assert!(
        message.contains("`rest` has 63 accounts, but the program accepts at most 62"),
        "{message}"
    );
}

/// Past the limit the program rejects it too: 65 entries in a 64-entry
/// capacity, 10000 + 0*100 + TooManyAccountEntries(31).
#[test]
fn the_program_rejects_an_instruction_past_the_default_tier() {
    let (provider, vault_a, vault_b) = setup();

    let result = build_take_default(
        &provider,
        PROGRAM_ID,
        TakeDefaultAccounts {
            a: vault_a,
            b: vault_b,
            rest: vec![],
        },
    )
    .remaining_accounts(entries(63))
    .send_and_confirm();

    assert_custom_code(result, 10031);
}

#[test]
fn slots_is_the_exact_limit_in_the_client_and_in_the_program() {
    let (provider, vault_a, _) = setup();
    let accounts = |count| TakeSlotsAccounts {
        first: vault_a,
        rest: entries(count),
    };

    build_take_slots(&provider, PROGRAM_ID, accounts(5))
        .send_and_confirm()
        .expect("5 remaining accounts fit `slots = 5`");

    let message = client_limit_message(
        build_take_slots(&provider, PROGRAM_ID, accounts(6)).send_and_confirm(),
    );
    assert!(
        message.contains("`rest` has 6 accounts, but the program accepts at most 5"),
        "{message}"
    );

    let result = build_take_slots(&provider, PROGRAM_ID, accounts(0))
        .remaining_accounts(entries(6))
        .send_and_confirm();
    assert_custom_code(result, 10031);
}

#[test]
fn the_largest_list_takes_all_255_entries_and_none_more() {
    let (provider, vault_a, _) = setup();

    build_take_max(
        &provider,
        PROGRAM_ID,
        TakeMaxAccounts {
            first: vault_a,
            rest: entries(254),
        },
    )
    .send_and_confirm()
    .expect("1 declared and 254 remaining accounts are 255 entries");

    let result = build_take_max(
        &provider,
        PROGRAM_ID,
        TakeMaxAccounts {
            first: vault_a,
            rest: vec![],
        },
    )
    .remaining_accounts(entries(255))
    .send_and_confirm();
    assert!(result.is_err(), "256 entries must never succeed");
}

#[test]
fn report_compute_units() {
    let (provider, vault_a, vault_b) = setup();
    let touch = |rest| {
        build_touch_vaults(&provider, PROGRAM_ID, TouchVaultsAccounts { first: vault_a, rest })
            .send_and_confirm()
            .expect("touch_vaults should succeed")
            .compute_units_consumed
    };
    let by_hand = |rest| {
        build_touch_vaults_by_hand(
            &provider,
            PROGRAM_ID,
            TouchVaultsByHandAccounts { first: vault_a, rest },
        )
        .send_and_confirm()
        .expect("touch_vaults_by_hand should succeed")
        .compute_units_consumed
    };
    let constrained = |count: usize| {
        build_check_vault_authority(
            &provider,
            PROGRAM_ID,
            CheckVaultAuthorityAccounts {
                authority: provider.payer.address(),
                vaults: vec![meta(vault_a, false); count],
            },
        )
        .send_and_confirm()
        .expect("check_vault_authority should succeed")
        .compute_units_consumed
    };
    panic!(
        "CU REPORT {}: typed 0={} 1={} | by_hand 0={} 1={} | constrained 0={} 1={} 2={}",
        env!("CARGO_PKG_NAME"),
        touch(vec![]),
        touch(vec![meta(vault_b, true)]),
        by_hand(vec![]),
        by_hand(vec![meta(vault_b, true)]),
        constrained(0),
        constrained(1),
        constrained(2),
    );
}

/// One `Remaining<Account<Vault>>` item costs no more compute than the same
/// owner check and load written in the handler. Each instruction runs with no
/// item and with one, so dispatch and fixed costs cancel out.
#[test]
fn a_typed_item_costs_no_more_than_the_same_checks_written_by_hand() {
    let (provider, vault_a, vault_b) = setup();
    let typed = |rest| {
        build_touch_vaults(&provider, PROGRAM_ID, TouchVaultsAccounts { first: vault_a, rest })
            .send_and_confirm()
            .expect("touch_vaults should succeed")
            .compute_units_consumed
    };
    let by_hand = |rest| {
        build_touch_vaults_by_hand(
            &provider,
            PROGRAM_ID,
            TouchVaultsByHandAccounts { first: vault_a, rest },
        )
        .send_and_confirm()
        .expect("touch_vaults_by_hand should succeed")
        .compute_units_consumed
    };

    let typed_item = typed(vec![meta(vault_b, true)]) - typed(vec![]);
    let by_hand_item = by_hand(vec![meta(vault_b, true)]) - by_hand(vec![]);
    assert!(
        typed_item <= by_hand_item,
        "one typed item: {typed_item} CU, one item by hand: {by_hand_item} CU"
    );
}

/// A list without `mut` keeps the flags the caller gave each account.
#[test]
fn a_list_without_mut_keeps_each_accounts_own_flags() {
    let (provider, vault_a, vault_b) = setup();

    build_take_slots(
        &provider,
        PROGRAM_ID,
        TakeSlotsAccounts {
            first: vault_a,
            rest: vec![meta(vault_b, true), meta(Address::default(), false)],
        },
    )
    .send_and_confirm()
    .expect("a writable and a read-only account are both accepted");
}

/// An accounts struct without a `Remaining` field takes exactly its declared
/// accounts: 10000 + 0*100 + TooManyAccountEntries(31).
#[test]
fn a_struct_without_a_list_rejects_an_extra_account() {
    let (provider, vault_a, vault_b) = setup();

    let result = build_touch_strict(
        &provider,
        PROGRAM_ID,
        TouchStrictAccounts {
            a: vault_a,
            b: vault_b,
        },
    )
    .remaining_accounts(entries(1))
    .send_and_confirm();

    assert_custom_code(result, 10031);
}

// ---- the rules: signer, executable, owner, rent_exempt ----

#[test]
fn the_signer_rule_passes_a_signer_and_rejects_one_that_did_not_sign() {
    let (provider, vault_a, vault_b) = setup();
    let payer = provider.payer.address();

    build_check_signer_rule(
        &provider,
        PROGRAM_ID,
        CheckSignerRuleAccounts {
            first: vault_a,
            rest: vec![],
        },
    )
    .remaining_accounts(vec![AccountMeta {
        address: payer,
        is_signer: true,
        is_writable: true,
    }])
    .send_and_confirm()
    .expect("a signing account passes the signer rule");

    let result = build_check_signer_rule(
        &provider,
        PROGRAM_ID,
        CheckSignerRuleAccounts {
            first: vault_a,
            rest: vec![],
        },
    )
    .remaining_accounts(vec![meta(vault_b, false)])
    .send_and_confirm();
    assert_custom_code(result, 10102);
}

/// 10000 + 1*100 + ConstraintExecutable(7).
#[test]
fn the_executable_rule_passes_a_program_and_rejects_a_vault() {
    let (provider, vault_a, vault_b) = setup();

    build_check_executable_rule(
        &provider,
        PROGRAM_ID,
        CheckExecutableRuleAccounts {
            first: vault_a,
            rest: vec![meta(SYSTEM_PROGRAM_ID, false)],
        },
    )
    .send_and_confirm()
    .expect("the system program is executable");

    let result = build_check_executable_rule(
        &provider,
        PROGRAM_ID,
        CheckExecutableRuleAccounts {
            first: vault_a,
            rest: vec![meta(vault_b, false)],
        },
    )
    .send_and_confirm();
    assert_custom_code(result, 10107);
}

#[test]
fn the_owner_and_rent_rules_pass_the_payer_and_reject_a_vault_and_an_unfunded_address() {
    let (provider, vault_a, vault_b) = setup();
    let payer = provider.payer.address();
    let rules = |item: Address| CheckOwnerRentRulesAccounts {
        first: vault_a,
        rest: vec![meta(item, false)],
    };

    build_check_owner_rent_rules(&provider, PROGRAM_ID, rules(payer))
        .send_and_confirm()
        .expect("a system-owned, funded account passes both rules");

    assert_custom_code(
        build_check_owner_rent_rules(&provider, PROGRAM_ID, rules(vault_b)).send_and_confirm(),
        10104,
    );
    assert_custom_code(
        build_check_owner_rent_rules(&provider, PROGRAM_ID, rules(Keypair::new().address()))
            .send_and_confirm(),
        10105,
    );
}

/// `vault_a` holds the payer as its authority and `vault_b` the zero address,
/// so `vault_b` at slot 2 fails the relation: 10000 + 2*100 + Unauthorized(21).
#[test]
fn a_relation_passes_matching_items_and_rejects_one_that_differs() {
    let (provider, vault_a, vault_b) = setup();
    let accounts = |vaults| CheckVaultAuthorityAccounts {
        authority: provider.payer.address(),
        vaults,
    };

    build_check_vault_authority(&provider, PROGRAM_ID, accounts(vec![meta(vault_a, false)]))
        .send_and_confirm()
        .expect("a vault whose authority signed passes the relation");

    let both = vec![meta(vault_a, false), meta(vault_b, false)];
    assert_custom_code(
        build_check_vault_authority(&provider, PROGRAM_ID, accounts(both)).send_and_confirm(),
        10221,
    );
}

/// The relation runs on each item the handler reads, at that item's slot:
/// reading only the first item never checks the second.
#[test]
fn a_relation_runs_on_the_items_the_handler_reads() {
    let (provider, vault_a, vault_b) = setup();
    let accounts = |vaults| CheckFirstVaultAuthorityAccounts {
        authority: provider.payer.address(),
        vaults,
    };

    let unread_mismatch = vec![meta(vault_a, false), meta(vault_b, false)];
    build_check_first_vault_authority(&provider, PROGRAM_ID, accounts(unread_mismatch))
        .send_and_confirm()
        .expect("the second vault is never read, so its relation never runs");

    let read_mismatch = vec![meta(vault_b, false), meta(vault_a, false)];
    assert_custom_code(
        build_check_first_vault_authority(&provider, PROGRAM_ID, accounts(read_mismatch))
            .send_and_confirm(),
        10121,
    );
}
