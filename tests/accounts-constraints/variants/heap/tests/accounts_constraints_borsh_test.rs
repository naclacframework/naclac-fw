use naclac_client::*;
use accounts_constraints_borsh_client::{
    fetch_ledger, fetch_note, fetch_vault,
    get_ledger_pda, get_note_pda, get_seeded_pda, get_typed_seeded_pda, get_vault_pda,
    LEDGER_DISCRIMINATOR,
    instructions::{
        build_init_if_needed_keyed, build_init_keyed, InitIfNeededKeyedAccounts, InitKeyedAccounts,
        build_check_min_value, build_check_min_value_unmet, CheckMinValueAccounts,
        CheckMinValueUnmetAccounts,
        build_check_address, build_check_address_relational, build_check_duplicate_mut,
        build_check_executable, CheckDuplicateMutAccounts,
        build_check_external_pda, build_check_owner, build_check_owner_relational,
        build_check_system_account, CheckSystemAccountAccounts,
        build_check_rent_exempt, build_close_vault, build_close_vault_self,
        build_init_if_needed_ledger, build_init_note, build_init_seeded, build_init_vault, build_related_vault,
        build_related_vault_custom_error, build_require_signer, build_touch_mut_vault,
        build_init_typed_seeded, build_touch_seeded, build_touch_typed_seeded, CheckAddressAccounts, CheckAddressRelationalAccounts,
        CheckExecutableAccounts, CheckExternalPdaAccounts, CheckOwnerAccounts,
        CheckOwnerRelationalAccounts, CheckRentExemptAccounts,
        CloseVaultAccounts, CloseVaultSelfAccounts, InitIfNeededLedgerAccounts,
        InitNoteAccounts, InitSeededAccounts, InitTypedSeededAccounts, InitVaultAccounts, RelatedVaultAccounts,
        RelatedVaultCustomErrorAccounts, RequireSignerAccounts, TouchMutVaultAccounts,
        TouchSeededAccounts, TouchTypedSeededAccounts,
    },
    types::PROGRAM_ID,
};

fn setup() -> NaclacProvider {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider")
}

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

/// `init` + `payer` + `space`: account created, discriminator written,
/// sized/funded via the explicit `space = 8 + size_of::<Vault>()` expression.
#[test]
fn init_creates_discriminator_and_rent_exempt_account() {
    let provider = setup();
    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);

    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");

    let vault = fetch_vault(&provider, &vault_pda).expect("vault should be readable after init");
    assert_eq!(vault.value, 0);
    assert_eq!(vault.admin, provider.payer.address());

    let account = provider.get_account(&vault_pda).expect("vault account should exist");
    assert!(account.lamports > 0, "init'd account must be funded (rent-exempt)");
}

/// `init_if_needed`: the first call creates the account and sets its value;
/// a second call with a *different* argument must not overwrite it — the
/// account-creation CPI is skipped, and (per the handler's own sentinel
/// guard) so is the value write.
#[test]
fn init_if_needed_second_call_does_not_overwrite() {
    let provider = setup();
    let (ledger_pda, _bump) = get_ledger_pda(&PROGRAM_ID);

    build_init_if_needed_ledger(
        &provider,
        PROGRAM_ID,
        42,
        InitIfNeededLedgerAccounts {
            payer: provider.payer.address(),
            ledger: ledger_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("first init_if_needed_ledger call should create the account");

    build_init_if_needed_ledger(
        &provider,
        PROGRAM_ID,
        99,
        InitIfNeededLedgerAccounts {
            payer: provider.payer.address(),
            ledger: ledger_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("second init_if_needed_ledger call must succeed as a no-op, not error");

    let ledger = fetch_ledger(&provider, &ledger_pda).expect("ledger should be readable");
    assert_eq!(
        ledger.value, 42,
        "second init_if_needed call must not re-initialize/overwrite existing data"
    );
}

fn planted_ledger(
    provider: &NaclacProvider,
    owner: &Address,
    discriminator_set: bool,
) -> Keypair {
    let ledger = Keypair::new();
    let mut data = vec![0u8; 64];
    if discriminator_set {
        data[..LEDGER_DISCRIMINATOR.len()].copy_from_slice(LEDGER_DISCRIMINATOR);
    }
    provider
        .set_account(&ledger.address(), data, owner, 10_000_000)
        .expect("planting the ledger account should succeed");
    ledger
}

/// `init_if_needed` on an existing keypair account: one owned by another
/// program is rejected even though it carries this program's discriminator,
/// and one owned by this program is accepted and loaded.
#[test]
fn init_if_needed_accepts_only_an_existing_account_owned_by_the_program() {
    let provider = setup();
    let foreign_owner = Keypair::new().address();

    let foreign = planted_ledger(&provider, &foreign_owner, true);
    let rejected = build_init_if_needed_keyed(
        &provider,
        PROGRAM_ID,
        InitIfNeededKeyedAccounts {
            payer: provider.payer.address(),
            ledger: foreign.address(),
            system_program: Address::default(),
        },
    )
    .signer(&foreign)
    .send_and_confirm();
    // `InitIfNeededKeyed { payer, ledger, .. }` — `ledger` is field index 1 ->
    // 10000 + 1*100 + ConstraintOwner(4) = 10104.
    assert_custom_code(rejected, 10104);

    let own = planted_ledger(&provider, &PROGRAM_ID, true);
    build_init_if_needed_keyed(
        &provider,
        PROGRAM_ID,
        InitIfNeededKeyedAccounts {
            payer: provider.payer.address(),
            ledger: own.address(),
            system_program: Address::default(),
        },
    )
    .signer(&own)
    .send_and_confirm()
    .expect("an existing account owned by the program must be accepted");
    let ledger = fetch_ledger(&provider, &own.address()).expect("ledger should be readable");
    let value = ledger.value;
    assert_eq!(value, 1);
}

/// `init` on an account a client already allocated: one holding zeroed data
/// and owned by this program is initialized in place, and one owned by
/// another program is rejected.
#[test]
fn init_adopts_only_a_zeroed_account_owned_by_the_program() {
    let provider = setup();
    let foreign_owner = Keypair::new().address();

    let foreign = planted_ledger(&provider, &foreign_owner, false);
    let rejected = build_init_keyed(
        &provider,
        PROGRAM_ID,
        InitKeyedAccounts {
            payer: provider.payer.address(),
            ledger: foreign.address(),
            system_program: Address::default(),
        },
    )
    .signer(&foreign)
    .send_and_confirm();
    // `InitKeyed { payer, ledger, .. }` — `ledger` is field index 1 ->
    // 10000 + 1*100 + ConstraintOwner(4) = 10104.
    assert_custom_code(rejected, 10104);

    let own = planted_ledger(&provider, &PROGRAM_ID, false);
    build_init_keyed(
        &provider,
        PROGRAM_ID,
        InitKeyedAccounts {
            payer: provider.payer.address(),
            ledger: own.address(),
            system_program: Address::default(),
        },
    )
    .signer(&own)
    .send_and_confirm()
    .expect("a zeroed account owned by the program must be initialized in place");
    let ledger = fetch_ledger(&provider, &own.address()).expect("ledger should be readable");
    let value = ledger.value;
    assert_eq!(value, 1);
}

/// `signer`: a required signature that isn't provided must be rejected;
/// providing it must succeed.
#[test]
fn signer_constraint_rejects_missing_signature_accepts_real_one() {
    let provider = setup();
    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);

    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");

    let authority = Keypair::new();

    let missing_sig_result = build_require_signer(
        &provider,
        PROGRAM_ID,
        RequireSignerAccounts {
            vault: vault_pda,
            authority: authority.address(),
        },
    )
    .send_and_confirm();
    assert!(
        missing_sig_result.is_err(),
        "require_signer must reject when `authority` doesn't actually sign the transaction"
    );

    build_require_signer(
        &provider,
        PROGRAM_ID,
        RequireSignerAccounts {
            vault: vault_pda,
            authority: authority.address(),
        },
    )
    .signer(&authority)
    .send_and_confirm()
    .expect("require_signer must succeed once `authority` actually signs");
}

/// `owner`: rejects an account whose owning program doesn't match. A fresh,
/// never-created keypair is implicitly owned by the System Program; an
/// already-initialized `Vault` PDA is owned by our own program instead.
#[test]
fn owner_constraint_rejects_wrong_owning_program() {
    let provider = setup();
    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);

    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");

    let system_owned = Keypair::new();
    build_check_owner(
        &provider,
        PROGRAM_ID,
        CheckOwnerAccounts {
            target: system_owned.address(),
        },
    )
    .send_and_confirm()
    .expect("a fresh, never-created account (implicitly System-owned) must be accepted");

    let wrong_owner_result = build_check_owner(
        &provider,
        PROGRAM_ID,
        CheckOwnerAccounts { target: vault_pda },
    )
    .send_and_confirm();
    // `CheckOwner { target }` — `target` is field index 0 ->
    // 10000 + 0*100 + ConstraintOwner(4) = 10004.
    assert_custom_code(wrong_owner_result, 10004);
}

/// `address`: rejects an account whose own key doesn't match the expected
/// constant — distinct from `owner` (checks the account's *own* key, not
/// its owning program).
#[test]
fn address_constraint_rejects_mismatched_key() {
    let provider = setup();

    build_check_address(
        &provider,
        PROGRAM_ID,
        CheckAddressAccounts {
            target: SYSTEM_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("passing the real System Program account must be accepted");

    let mismatched_result = build_check_address(
        &provider,
        PROGRAM_ID,
        CheckAddressAccounts {
            target: provider.payer.address(),
        },
    )
    .send_and_confirm();
    // `CheckAddress { target }` — `target` is field index 0 ->
    // 10000 + 0*100 + ConstraintAddress(3) = 10003.
    assert_custom_code(mismatched_result, 10003);
}

/// `owner = <another field>` (relational form): `expected_owner` is
/// declared after `target` in the Accounts struct, proving the check
/// resolves it by index into the raw accounts slice rather than by
/// referencing an already-loaded local variable.
#[test]
fn owner_constraint_relational_rejects_wrong_owning_program() {
    let provider = setup();

    let system_owned = Keypair::new();
    build_check_owner_relational(
        &provider,
        PROGRAM_ID,
        CheckOwnerRelationalAccounts {
            target: system_owned.address(),
            expected_owner: SYSTEM_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("a fresh, System-owned account must be accepted when expected_owner is the System Program");

    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);
    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");

    let wrong_owner_result = build_check_owner_relational(
        &provider,
        PROGRAM_ID,
        CheckOwnerRelationalAccounts {
            target: vault_pda,
            expected_owner: SYSTEM_PROGRAM_ID,
        },
    )
    .send_and_confirm();
    // `CheckOwnerRelational { target, expected_owner }` — `target` is field
    // index 0 -> 10000 + 0*100 + ConstraintOwner(4) = 10004.
    assert_custom_code(wrong_owner_result, 10004);
}

/// `address = <another field>` (relational form) — same ordering proof as
/// the `owner` relational test above.
#[test]
fn address_constraint_relational_rejects_mismatched_key() {
    let provider = setup();

    build_check_address_relational(
        &provider,
        PROGRAM_ID,
        CheckAddressRelationalAccounts {
            target: SYSTEM_PROGRAM_ID,
            expected_address: SYSTEM_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("matching target/expected_address must be accepted");

    let mismatched_result = build_check_address_relational(
        &provider,
        PROGRAM_ID,
        CheckAddressRelationalAccounts {
            target: SYSTEM_PROGRAM_ID,
            expected_address: provider.payer.address(),
        },
    )
    .send_and_confirm();
    // `CheckAddressRelational { target, expected_address }` — `target` is
    // field index 0 -> 10000 + 0*100 + ConstraintAddress(3) = 10003.
    assert_custom_code(mismatched_result, 10003);
}

/// `mut`: the framework requires the account actually be marked writable on
/// the transaction. The generated SDK's typed builder always marks this
/// slot writable per the IDL, so the negative case is produced by taking
/// the built `InstructionBuilder` and flipping the raw `AccountMeta`
/// ourselves — proving the runtime check, not just the SDK's own honesty.
#[test]
fn mut_constraint_rejects_non_writable_account_meta() {
    let provider = setup();
    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);

    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");

    build_touch_mut_vault(
        &provider,
        PROGRAM_ID,
        TouchMutVaultAccounts { vault: vault_pda },
    )
    .send_and_confirm()
    .expect("touch_mut_vault with a correctly-writable account must succeed");

    let mut builder = build_touch_mut_vault(
        &provider,
        PROGRAM_ID,
        TouchMutVaultAccounts { vault: vault_pda },
    );
    let vault_idx = builder
        .account_names
        .iter()
        .position(|name| *name == "vault")
        .expect("vault account slot must be present in the built instruction");
    builder.accounts[vault_idx].is_writable = false;

    let result = builder.send_and_confirm();
    // `TouchMutVault { vault }` — `vault` is field index 0 ->
    // 10000 + 0*100 + ConstraintMut(1) = 10001.
    assert_custom_code(result, 10001);
}

/// The `has_one`-equivalent relation mechanism (`admin = authority`):
/// rejects when `vault.admin` doesn't match the `authority` account passed
/// in, accepts when it does.
#[test]
fn relation_constraint_rejects_mismatched_admin() {
    let provider = setup();
    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);

    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");
    // `init_vault` sets `vault.admin = payer.address()`.

    let stranger = Keypair::new();
    let mismatched_result = build_related_vault(
        &provider,
        PROGRAM_ID,
        RelatedVaultAccounts {
            vault: vault_pda,
            authority: stranger.address(),
        },
    )
    .signer(&stranger)
    .send_and_confirm();
    // `RelatedVault { vault, authority }` — the relation check (`admin =
    // authority`) is attached to `vault`, field index 0, and (no
    // `custom_error` given) emits `NaclacError::Unauthorized` ->
    // 10000 + 0*100 + Unauthorized(21) = 10021.
    assert_custom_code(mismatched_result, 10021);

    build_related_vault(
        &provider,
        PROGRAM_ID,
        RelatedVaultAccounts {
            vault: vault_pda,
            authority: provider.payer.address(),
        },
    )
    .send_and_confirm()
    .expect("related_vault must succeed when `authority` matches `vault.admin`");
}

/// `seeds` + a bare `bump` on an existing account whose seeds are all
/// constants: the address and canonical bump are computed at compile time,
/// and the initialized PDA is accepted.
#[test]
fn seeds_constraint_with_constant_seeds_accepts_the_canonical_pda() {
    let provider = setup();
    let (seeded_pda, _bump) = get_seeded_pda(&PROGRAM_ID);

    build_init_seeded(
        &provider,
        PROGRAM_ID,
        InitSeededAccounts {
            payer: provider.payer.address(),
            seeded: seeded_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_seeded should succeed");

    build_touch_seeded(
        &provider,
        PROGRAM_ID,
        TouchSeededAccounts { seeded: seeded_pda },
    )
    .send_and_confirm()
    .expect("touch_seeded on the canonical PDA should succeed");
}

/// `close`: drains the target's lamports to `destination` and zeroes its
/// data; the account can't be loaded as a `Vault` again afterward.
#[test]
fn close_drains_lamports_and_account_cannot_be_reused() {
    let provider = setup();
    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);

    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");

    let payer_lamports_before = provider
        .get_account(&provider.payer.address())
        .expect("payer account should exist")
        .lamports;

    build_close_vault(
        &provider,
        PROGRAM_ID,
        CloseVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
        },
    )
    .send_and_confirm()
    .expect("close_vault should succeed");

    let payer_lamports_after = provider
        .get_account(&provider.payer.address())
        .expect("payer account should exist")
        .lamports;
    assert!(
        payer_lamports_after > payer_lamports_before,
        "closing the vault must transfer its lamports to the payer"
    );

    let reuse_result = build_touch_mut_vault(
        &provider,
        PROGRAM_ID,
        TouchMutVaultAccounts { vault: vault_pda },
    )
    .send_and_confirm();
    // `close = payer` reassigns `vault` to the System Program and zeroes its
    // data (`close_account.rs`). Reloading it via `TouchMutVault { vault }`
    // (field index 0) hits `security.rs`'s default owner check (metadata
    // check, runs before `Account::try_from`'s discriminator check) first:
    // owner is now the System Program, not our program -> ConstraintOwner(4).
    // 10000 + 0*100 + 4 = 10004.
    assert_custom_code(reuse_result, 10004);
}

/// `executable`: rejects an account whose `executable` flag isn't set.
/// Meaningful specifically on a plain `UncheckedAccount` field (not `Program<T>`,
/// which already enforces executable-ness internally on its own) — the real
/// System Program account (genuinely executable) must be accepted, and the
/// payer's own signer account (not executable) must be rejected.
#[test]
fn executable_constraint_rejects_non_executable_account() {
    let provider = setup();

    build_check_executable(
        &provider,
        PROGRAM_ID,
        CheckExecutableAccounts {
            target: SYSTEM_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("the real System Program account (executable) must be accepted");

    let non_executable_result = build_check_executable(
        &provider,
        PROGRAM_ID,
        CheckExecutableAccounts {
            target: provider.payer.address(),
        },
    )
    .send_and_confirm();
    // `CheckExecutable { target }` — `target` is field index 0 ->
    // 10000 + 0*100 + ConstraintExecutable(7) = 10007.
    assert_custom_code(non_executable_result, 10007);
}

/// A `mut` account passed in two slots is rejected with
/// `ConstraintDuplicateMutableAccount`(25), reported at the `mut` account's own
/// slot — 10000 + slot*100 + 25 — whether the other occurrence is `mut`, is
/// read-only, comes before it, or comes after it.
#[test]
fn duplicate_mutable_account_reports_the_mut_slot() {
    let provider = setup();
    let authority = provider.payer.address();
    let distinct = || Keypair::new().address();

    build_check_duplicate_mut(
        &provider,
        PROGRAM_ID,
        CheckDuplicateMutAccounts {
            authority,
            first: distinct(),
            second: distinct(),
            observer: distinct(),
        },
    )
    .send_and_confirm()
    .expect("four distinct accounts must be accepted");

    let shared = distinct();

    let both_mut = build_check_duplicate_mut(
        &provider,
        PROGRAM_ID,
        CheckDuplicateMutAccounts {
            authority,
            first: shared,
            second: shared,
            observer: distinct(),
        },
    )
    .send_and_confirm();
    assert_custom_code(both_mut, 10125);

    let read_only_alias_after = build_check_duplicate_mut(
        &provider,
        PROGRAM_ID,
        CheckDuplicateMutAccounts {
            authority,
            first: distinct(),
            second: shared,
            observer: shared,
        },
    )
    .send_and_confirm();
    assert_custom_code(read_only_alias_after, 10225);

    let read_only_alias_of_first = build_check_duplicate_mut(
        &provider,
        PROGRAM_ID,
        CheckDuplicateMutAccounts {
            authority,
            first: shared,
            second: distinct(),
            observer: shared,
        },
    )
    .send_and_confirm();
    assert_custom_code(read_only_alias_of_first, 10125);

    let read_only_alias_before = build_check_duplicate_mut(
        &provider,
        PROGRAM_ID,
        CheckDuplicateMutAccounts {
            authority,
            first: authority,
            second: distinct(),
            observer: distinct(),
        },
    )
    .send_and_confirm();
    assert_custom_code(read_only_alias_before, 10125);
}

/// `rent_exempt`: rejects an account whose lamport balance is below the
/// rent-exempt minimum for its (0-byte) data length. The default payer is
/// funded with a huge SOL balance by `NaclacProvider::new_litesvm`, so it
/// trivially qualifies as rent-exempt for a 0-byte account (~890880
/// lamports minimum); a freshly-airdropped account funded with only 1,000
/// lamports does not.
#[test]
fn rent_exempt_constraint_rejects_underfunded_account() {
    let provider = setup();

    build_check_rent_exempt(
        &provider,
        PROGRAM_ID,
        CheckRentExemptAccounts {
            target: provider.payer.address(),
        },
    )
    .send_and_confirm()
    .expect("the well-funded payer account must be accepted as rent-exempt");

    let underfunded = Keypair::new();
    provider
        .set_account_lamports(&underfunded.address(), 1_000)
        .expect("setting a tiny, deliberately-underfunded lamport balance should succeed");

    let underfunded_result = build_check_rent_exempt(
        &provider,
        PROGRAM_ID,
        CheckRentExemptAccounts {
            target: underfunded.address(),
        },
    )
    .send_and_confirm();
    // `CheckRentExempt { target }` — `target` is field index 0 ->
    // 10000 + 0*100 + ConstraintRentExempt(5) = 10005.
    assert_custom_code(underfunded_result, 10005);
}

/// `close`'s self-close guard: passing the *same* address for both the
/// account being closed and its own destination must be rejected with
/// `NaclacError::ConstraintClose`, unconditionally, before any other close
/// logic (lamport transfer, data wipe, reassignment) runs. Every existing
/// `close` test (`close_vault`) only exercises the success path with a
/// distinct destination.
#[test]
fn close_rejects_self_close() {
    let provider = setup();

    let target = Keypair::new();

    let result = build_close_vault_self(
        &provider,
        PROGRAM_ID,
        CloseVaultSelfAccounts {
            target: target.address(),
            destination: target.address(),
        },
    )
    .send_and_confirm();
    // `CloseVaultSelf { target, destination }` — the self-close guard
    // (`close_account.rs`, target == dest check) fires on `target`, field
    // index 0 -> 10000 + 0*100 + ConstraintClose(26) = 10026.
    assert_custom_code(result, 10026);
}

/// Relation constraint custom error (`field @ CustomError` syntax):
/// `admin = authority @ VaultError::WrongAdmin` replaces the default
/// `NaclacError::Unauthorized` with the custom error's own code on a
/// mismatch — never exercised elsewhere, since `related_vault` only takes
/// the default-error path.
#[test]
fn relation_constraint_custom_error_replaces_default_unauthorized() {
    let provider = setup();
    let (vault_pda, _bump) = get_vault_pda(&PROGRAM_ID);

    build_init_vault(
        &provider,
        PROGRAM_ID,
        InitVaultAccounts {
            payer: provider.payer.address(),
            vault: vault_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_vault should succeed");

    let stranger = Keypair::new();
    let mismatched_result = build_related_vault_custom_error(
        &provider,
        PROGRAM_ID,
        RelatedVaultCustomErrorAccounts {
            vault: vault_pda,
            authority: stranger.address(),
        },
    )
    .signer(&stranger)
    .send_and_confirm();
    // `admin = authority @ VaultError::WrongAdmin` — the `@` custom-error
    // suffix replaces the default `NaclacError::Unauthorized` with
    // `VaultError::WrongAdmin`'s own code. `#[error_code]` offsets custom
    // discriminants by 6000 (`derive/src/error_code.rs`); with no
    // explicit discriminant, `WrongAdmin` (the enum's only variant) lands
    // at exactly 6000 — a genuinely different codespace from
    // `NaclacError`'s 3000s, proving the custom-error path fired instead
    // of the default (which would have been 10021, as in
    // `relation_constraint_rejects_mismatched_admin` above).
    assert_custom_code(mismatched_result, 6000);

    build_related_vault_custom_error(
        &provider,
        PROGRAM_ID,
        RelatedVaultCustomErrorAccounts {
            vault: vault_pda,
            authority: provider.payer.address(),
        },
    )
    .send_and_confirm()
    .expect("related_vault_custom_error must succeed when `authority` matches `vault.admin`");
}

/// `seeds::program`: derives/validates a PDA against a program ID other
/// than the current program — here the real, well-known System Program
/// ID. The correctly-derived PDA (matching bump) must be accepted; a
/// deliberately wrong bump must be rejected with
/// `NaclacError::ConstraintSeeds`, the same as an on-program PDA would be.
#[test]
fn seeds_program_constraint_derives_pda_against_external_program() {
    let provider = setup();

    let seed: &[u8] = b"external_pda";
    let authority = provider.payer.address();
    let authority_seed: &[u8] = authority.as_ref();
    let (external_pda, external_bump) =
        Address::find_program_address(&[seed, authority_seed], &SYSTEM_PROGRAM_ID);

    build_check_external_pda(
        &provider,
        PROGRAM_ID,
        external_bump,
        CheckExternalPdaAccounts {
            target: external_pda,
            authority,
        },
    )
    .send_and_confirm()
    .expect(
        "a PDA correctly derived against the external (System) program with the right bump must be accepted",
    );

    let wrong_bump = external_bump.wrapping_sub(1);
    let wrong_result = build_check_external_pda(
        &provider,
        PROGRAM_ID,
        wrong_bump,
        CheckExternalPdaAccounts {
            target: external_pda,
            authority,
        },
    )
    .send_and_confirm();
    // `CheckExternalPda { target, authority }` — `target` is field index 0 ->
    // 10000 + 0*100 + ConstraintSeeds(6) = 10006.
    assert_custom_code(wrong_result, 10006);
}

/// An explicit `bump = <value>` on an `UncheckedAccount` is used as given: one
/// hash and a compare, with no proof that the bump is canonical. A
/// non-canonical bump with the address it derives is accepted.
#[test]
fn an_explicit_bump_on_an_unchecked_account_is_not_checked_to_be_canonical() {
    let provider = setup();

    let seed: &[u8] = b"external_pda";
    let authority = provider.payer.address();
    let authority_seed: &[u8] = authority.as_ref();
    let (_, canonical_bump) =
        Address::find_program_address(&[seed, authority_seed], &SYSTEM_PROGRAM_ID);
    let (other_bump, other_address) = (0..canonical_bump)
        .rev()
        .find_map(|bump| {
            Address::create_program_address(&[seed, authority_seed, &[bump]], &SYSTEM_PROGRAM_ID)
                .ok()
                .map(|address| (bump, address))
        })
        .expect("a non-canonical bump that derives an address exists");

    build_check_external_pda(
        &provider,
        PROGRAM_ID,
        other_bump,
        CheckExternalPdaAccounts {
            target: other_address,
            authority,
        },
    )
    .send_and_confirm()
    .expect("a bump that derives the account's own address must be accepted as given");
}

/// Real end-to-end proof that `init` on a heap-layout `#[account]` with a
/// `#[max_len]` `Vec`/`String` field allocates the real serialized size
/// (`Note::SPACE`) by default, not `size_of::<Note>()` (naclac-derive gap
/// #3). Writes a 190-byte name (close to the 200-byte `#[max_len]` cap) with
/// no explicit `space =` on the `init` — this only succeeds if the account
/// was allocated with real room for the string, not the much smaller
/// in-memory `String` pointer/len/cap representation.
#[test]
fn init_note_allocates_real_max_len_space_not_in_memory_struct_size() {
    let provider = setup();
    let (note_pda, _bump) = get_note_pda(&PROGRAM_ID);

    let name = "x".repeat(190);

    build_init_note(
        &provider,
        PROGRAM_ID,
        name.clone(),
        InitNoteAccounts {
            payer: provider.payer.address(),
            note: note_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect(
        "init_note with a 190-byte name and no explicit space= must succeed \
         if the default space computation uses Note::SPACE",
    );

    let note = fetch_note(&provider, &note_pda).expect("note should be readable");
    assert_eq!(note.name, name);
}

/// Real end-to-end proof that `init` handles a target account that already
/// holds lamports (e.g. a PDA that received a plain SOL transfer before
/// this instruction ran) — previously `create_account_signed` always used
/// the raw `CreateAccount` System instruction, which requires a
/// zero-lamport target and fails with `AccountAlreadyInUse` otherwise (see
/// `derive/docs/derive-accounts-gaps-audit.md`'s gap #4). Pre-funds
/// `seeded_pda` directly (a plain SOL transfer, not via the program at all)
/// before calling `init_seeded` against it.
#[test]
fn init_succeeds_against_a_pre_funded_pda() {
    let provider = setup();
    let (seeded_pda, _bump) = get_seeded_pda(&PROGRAM_ID);

    transfer_sol(&provider, &seeded_pda, 1_000_000)
        .expect("pre-funding the PDA with a plain SOL transfer should succeed");

    build_init_seeded(
        &provider,
        PROGRAM_ID,
        InitSeededAccounts {
            payer: provider.payer.address(),
            seeded: seeded_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init should succeed against a pre-funded PDA, not fail with AccountAlreadyInUse");
}

/// A constraint defined outside the derive (`min_value::min = N`, in the
/// program's own `min_value` module): it passes when the account's `value`
/// is at least `N` and fails with `Unauthorized` otherwise.
#[test]
fn a_constraint_defined_outside_the_derive_is_enforced() {
    let provider = setup();
    let (seeded_pda, _bump) = get_seeded_pda(&PROGRAM_ID);

    build_init_seeded(
        &provider,
        PROGRAM_ID,
        InitSeededAccounts {
            payer: provider.payer.address(),
            seeded: seeded_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_seeded should succeed");

    build_check_min_value(
        &provider,
        PROGRAM_ID,
        CheckMinValueAccounts { seeded: seeded_pda },
    )
    .send_and_confirm()
    .expect("a value of 7 satisfies min_value::min = 7");

    let unmet = build_check_min_value_unmet(
        &provider,
        PROGRAM_ID,
        CheckMinValueUnmetAccounts { seeded: seeded_pda },
    )
    .send_and_confirm();
    // `seeded` is field index 0 and the constraint returns `Unauthorized` (21):
    // 10000 + 0*100 + 21 = 10021.
    assert_custom_code(unmet, 10021);
}

fn init_typed_seeded_for(provider: &NaclacProvider, owner: &Keypair) -> Address {
    let (typed_seeded_pda, _bump) = get_typed_seeded_pda(&PROGRAM_ID, &owner.address());
    build_init_typed_seeded(
        provider,
        PROGRAM_ID,
        InitTypedSeededAccounts {
            payer: provider.payer.address(),
            owner: owner.address(),
            typed_seeded: typed_seeded_pda,
            system_program: Address::default(),
        },
    )
    .signer(owner)
    .send_and_confirm()
    .expect("init_typed_seeded should succeed");
    typed_seeded_pda
}

/// `seeds = Type::seeds(owner.address())`: the PDA is derived from the type's
/// prefix plus the owner account's address; init stores the canonical bump and
/// a later `bump = typed_seeded.bump` check accepts the same PDA.
#[test]
fn typed_seeds_accept_the_canonical_pda_and_store_its_bump() {
    let provider = setup();
    let owner = Keypair::new();
    let (expected_pda, expected_bump) =
        Address::find_program_address(&[b"typed_seeded", owner.address().as_ref()], &PROGRAM_ID);

    let typed_seeded_pda = init_typed_seeded_for(&provider, &owner);
    assert_eq!(typed_seeded_pda, expected_pda);

    build_touch_typed_seeded(
        &provider,
        PROGRAM_ID,
        TouchTypedSeededAccounts {
            owner: owner.address(),
            typed_seeded: typed_seeded_pda,
        },
    )
    .signer(&owner)
    .send_and_confirm()
    .expect("touch_typed_seeded on the canonical PDA should succeed");

    let raw = provider
        .get_account_data(&typed_seeded_pda)
        .expect("typed_seeded account should exist");
    assert_eq!(raw[8], expected_bump);
    assert_eq!(&raw[9..41], owner.address().as_ref());
    assert_eq!(u64::from_le_bytes(raw[41..49].try_into().unwrap()), 8);
}

/// A typed-seeds PDA derived for a different owner than the one signing is
/// rejected with `ConstraintSeeds`.
#[test]
fn typed_seeds_reject_a_pda_derived_for_a_different_owner() {
    let provider = setup();
    let owner = Keypair::new();
    let other_owner = Keypair::new();
    init_typed_seeded_for(&provider, &owner);
    let other_pda = init_typed_seeded_for(&provider, &other_owner);

    let result = build_touch_typed_seeded(
        &provider,
        PROGRAM_ID,
        TouchTypedSeededAccounts {
            owner: owner.address(),
            typed_seeded: other_pda,
        },
    )
    .signer(&owner)
    .send_and_confirm();
    // `typed_seeded` is field index 1: 10000 + 1*100 + ConstraintSeeds(6).
    assert_custom_code(result, 10106);
}

/// `SystemAccount`: accepts a wallet and a lamport-only PDA, and rejects an account of another
/// program and a PDA of other seeds.
#[test]
fn a_system_account_must_belong_to_the_system_program() {
    let provider = setup();
    let check = |wallet: Address, sol_vault: Address| {
        build_check_system_account(
            &provider,
            PROGRAM_ID,
            CheckSystemAccountAccounts { wallet, sol_vault },
        )
        .send_and_confirm()
    };
    let vault_of = |wallet: &Address| {
        Address::find_program_address(&[b"sol_vault", wallet.as_ref()], &PROGRAM_ID).0
    };

    let wallet = Keypair::new().address();
    check(wallet, vault_of(&wallet)).expect("a wallet and its SOL vault must be accepted");

    let another = Keypair::new().address();
    // `sol_vault` is field index 1 -> 10000 + 1*100 + ConstraintSeeds(6) = 10106.
    assert_custom_code(check(wallet, vault_of(&another)), 10106);
    assert_custom_code(check(wallet, another), 10106);

    provider
        .set_account(&another, vec![0; 8], &PROGRAM_ID, 10_000_000)
        .expect("the account should be stored");
    // `wallet` is field index 0 -> 10000 + 0*100 + ConstraintOwner(4) = 10004.
    assert_custom_code(check(another, vault_of(&another)), 10004);
}
