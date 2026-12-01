use naclac_client::*;
use pda_seeds_client::{
    get_child_pda, get_entry_pda, get_registry_pda, get_typed_child_pda, get_typed_entry_pda,
    instructions::{
        build_init_child, build_init_child_late, build_init_child_safe, build_init_entry,
        build_init_entry_late, build_init_registry, build_init_tagged_child, build_init_typed_child,
        build_init_typed_entry, build_touch_typed_entry_bare_bump, InitTypedChildAccounts,
        InitTypedEntryAccounts, TouchTypedEntryBareBumpAccounts,
        build_read_config_entry_bare_bump, InitChildLateAccounts, InitEntryLateAccounts,
        build_touch_config_entry_bare_bump, build_touch_config_entry_bare_bump_with_args,
        build_touch_entry_bare_bump, InitChildAccounts, InitChildSafeAccounts, InitEntryAccounts,
        InitRegistryAccounts, InitTaggedChildAccounts, ReadConfigEntryBareBumpAccounts,
        TouchConfigEntryBareBumpAccounts, TouchConfigEntryBareBumpWithArgsAccounts,
        TouchEntryBareBumpAccounts,
    },
    types::PROGRAM_ID,
    CONFIGENTRY_DISCRIMINATOR,
};

const SEED_REGISTRY: &[u8] = b"registry";
const SEED_ENTRY: &[u8] = b"entry";
const SEED_CHILD: &[u8] = b"child";
const SEED_CHILD_SAFE: &[u8] = b"child_safe";
const SEED_TAGGED_CHILD: &[u8] = b"tagged_child";
const SEED_CONFIG_ENTRY: &[u8] = b"config_entry";
const SEED_CHILD_LATE: &[u8] = b"child_late";
const SEED_ENTRY_LATE: &[u8] = b"entry_late";
const SEED_TYPED_ENTRY: &[u8] = b"typed_entry";
const SEED_TYPED_CHILD: &[u8] = b"typed_child";

/// Wire bytes of a `ConfigEntry` account: discriminator, `bump`, then
/// little-endian `value`. Packed and identical in every layout, so the
/// fixture does not depend on the layout's serializer.
fn config_entry_bytes(bump: u8, value: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(CONFIGENTRY_DISCRIMINATOR.len() + 9);
    out.extend_from_slice(CONFIGENTRY_DISCRIMINATOR);
    out.push(bump);
    out.extend_from_slice(&value.to_le_bytes());
    out
}

fn config_entry_value(raw: &[u8]) -> u64 {
    let start = CONFIGENTRY_DISCRIMINATOR.len() + 1;
    u64::from_le_bytes(
        raw[start..start + 8]
            .try_into()
            .unwrap_or_else(|_| panic!("config_entry value bytes")),
    )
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

#[test]
fn seed_expression_shapes_all_resolve_correctly() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    // --- Case 1: literal seed, bare bump, init ---
    let (registry_pda, registry_bump) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);

    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");

    // --- Case 2: dynamic seed via whole-account `.as_ref()`, init ---
    // On-chain, `registry.as_ref()` yields the registry PDA's own address
    // bytes (Account<T>: AsRefByteSlice) — mirror that here.
    let (entry_pda, _) =
        Address::find_program_address(&[SEED_ENTRY, registry_pda.as_ref()], &PROGRAM_ID);

    build_init_entry(
        &provider,
        PROGRAM_ID,
        InitEntryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            entry: entry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect(
        "init_entry should succeed — this is the exact seed shape \
         ZERO_COPY_BORSH_PARITY_AUDIT.md finding #3 broke on \
         (`token_a_mint.as_ref()` misrewritten as a Deref field access)",
    );

    // --- Case 3: dynamic seed + bare bump, existing (non-init) account ---
    // The confirmed zero-coverage gap from ZERO_COPY_CONSISTENCY_PLAN.md
    // Part 6e — forces the macro to read `entry.bump` back out of the
    // account's own already-loaded data at runtime.
    build_touch_entry_bare_bump(
        &provider,
        PROGRAM_ID,
        TouchEntryBareBumpAccounts {
            registry: registry_pda,
            entry: entry_pda,
        },
    )
    .send_and_confirm()
    .expect("touch_entry_bare_bump should succeed (auto-bump on existing zero-copy account)");

    // --- Case 5: nested field-access + method-chain seed, init ---
    // `registry.bump.to_le_bytes().as_ref()` — distinct from case 2's
    // whole-account access; exercises the generic seed-normalization
    // fallback's handling of a field-then-method chain.
    let registry_bump_bytes = registry_bump.to_le_bytes();
    let (child_pda, _) =
        Address::find_program_address(&[SEED_CHILD, registry_bump_bytes.as_ref()], &PROGRAM_ID);

    build_init_child(
        &provider,
        PROGRAM_ID,
        InitChildAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            child: child_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_child should succeed (nested field-access + method-chain seed)");
}

/// Closes the gap the other test above doesn't cover: that test hand-derives
/// every PDA via `Address::find_program_address` directly, so it proves the
/// *on-chain program's* validation logic is correct but never actually calls
/// the *generated SDK helpers* (`get_registry_pda`/`get_entry_pda`/
/// `get_child_pda`) at all — a bug in the generator itself (like the one
/// `get_child_pda` had: it used to type `registry_bump` as a 32-byte
/// `Address` and derive a completely wrong PDA) could exist here
/// undetected. This test calls the generated helpers directly and confirms
/// the SDK and the real deployed on-chain program agree — not just that the
/// numbers match, but that a transaction built with the SDK-derived address
/// is actually accepted by the program.
#[test]
fn generated_pda_helpers_agree_with_on_chain_program() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    // Hand-derived, as ground truth to compare the generated helpers against.
    let (registry_pda_manual, registry_bump) =
        Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);

    // The generated helper — this is the actual thing under test.
    let (registry_pda, registry_bump_from_sdk) = get_registry_pda(&PROGRAM_ID);
    assert_eq!(
        registry_pda, registry_pda_manual,
        "get_registry_pda must match the hand-derived PDA"
    );
    assert_eq!(registry_bump_from_sdk, registry_bump);

    // Use the SDK-derived address for the actual transaction — if the SDK
    // were wrong, the on-chain program would reject this outright.
    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry with the SDK-derived registry PDA should be accepted on-chain");

    let (entry_pda_manual, entry_bump) =
        Address::find_program_address(&[SEED_ENTRY, registry_pda.as_ref()], &PROGRAM_ID);
    let (entry_pda, entry_bump_from_sdk) = get_entry_pda(&PROGRAM_ID, &registry_pda);
    assert_eq!(
        entry_pda, entry_pda_manual,
        "get_entry_pda must match the hand-derived PDA"
    );
    assert_eq!(entry_bump_from_sdk, entry_bump);

    build_init_entry(
        &provider,
        PROGRAM_ID,
        InitEntryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            entry: entry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_entry with the SDK-derived entry PDA should be accepted on-chain");

    // This is the specific case that was broken: `get_child_pda` used to
    // take `registry_bump: &Address` (wrong — 32 bytes) instead of
    // `registry_bump: u8` (correct — 1 byte, matching the real on-chain
    // seed `registry.bump.to_le_bytes()`).
    let registry_bump_bytes = registry_bump.to_le_bytes();
    let (child_pda_manual, child_bump) =
        Address::find_program_address(&[SEED_CHILD, registry_bump_bytes.as_ref()], &PROGRAM_ID);
    let (child_pda, child_bump_from_sdk) = get_child_pda(&PROGRAM_ID, registry_bump);
    assert_eq!(
        child_pda, child_pda_manual,
        "get_child_pda must match the hand-derived PDA — this is the exact case that used \
         to silently compute a completely wrong address"
    );
    assert_eq!(child_bump_from_sdk, child_bump);

    build_init_child(
        &provider,
        PROGRAM_ID,
        InitChildAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            child: child_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_child with the SDK-derived child PDA should be accepted on-chain");
}

/// The other half of the on-chain/IDL/SDK consistency check: `init_child`
/// above proves a field-dependent seed with a *primitive* field type
/// (`u8`) gets a correctly-generated helper. This proves the opposite case
/// — a field-dependent seed whose field type is *not* a plain primitive
/// (`registry.label`, a `[u8; 4]` array) must NOT get a generated helper at
/// all. naclac-syn has no way to mechanically know how to turn an
/// arbitrary array/defined type into seed bytes the way it does for
/// primitives, so guessing would risk silently generating a helper that
/// computes the wrong PDA (exactly the bug `get_child_pda` had before it
/// was fixed) — the correct behavior is to skip it and leave a comment,
/// which this test asserts on the generated source directly.
#[test]
fn non_primitive_field_seed_pda_helper_is_correctly_skipped() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (registry_pda, registry_bump) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);

    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");
    let _ = registry_bump;

    // `init_registry` sets `registry.label = [0, 0, 0, 0]`, so hand-derive
    // against that same value — the on-chain program itself handles this
    // seed shape fine; only the *generated client helper* is intentionally
    // absent.
    let registry_label = [0u8, 0, 0, 0];
    let (tagged_child_pda, _) =
        Address::find_program_address(&[SEED_TAGGED_CHILD, registry_label.as_ref()], &PROGRAM_ID);

    build_init_tagged_child(
        &provider,
        PROGRAM_ID,
        InitTaggedChildAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            tagged_child: tagged_child_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect(
        "init_tagged_child should succeed on-chain even though no SDK PDA helper \
         exists for it — this seed shape is handled by the generic runtime \
         seed-normalization path, not a generated helper",
    );

    let generated_lib_rs = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/clients/rust/",
        env!("CARGO_PKG_NAME"),
        "/src/lib.rs"
    ));
    assert!(
        !generated_lib_rs.contains("pub fn get_tagged_child_pda"),
        "the generator must NOT invent a get_tagged_child_pda helper for a seed \
         that depends on a non-primitive field type (`registry.label: [u8; 4]`) — \
         guessing here risks silently generating a helper that computes the wrong \
         PDA, exactly like the original get_child_pda bug"
    );
    assert!(
        generated_lib_rs.contains("get_tagged_child_pda intentionally not generated"),
        "the generator should explain *why* the helper is missing, not just \
         silently omit it"
    );
}

/// Isolates one specific shape from `touch_entry_bare_bump`'s (Case 3 above):
/// there, the dynamic seed is a sibling *typed* `Account<Registry>` field
/// (`registry.as_ref()`), which `seed_binding_tokens` resolves via its
/// cross-field-reference special case. Here the sibling is a plain,
/// unchecked `UncheckedAccount` with `.address()` called on it
/// (`config_program_id.address().as_ref()`) — not a zero-copy account field,
/// so it falls through to the generic expression-peeling path instead. Both
/// are verify-only (never `init`), bare `bump`, reading the bump stored on
/// the existing account — this checks whether that mechanism holds for the
/// *generic* path the same way it already does for the cross-field one.
#[test]
fn bare_bump_verify_with_unchecked_account_seed_reference() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let config_program_id = Keypair::new().address();
    let (config_entry_pda, bump) = Address::find_program_address(
        &[SEED_CONFIG_ENTRY, config_program_id.as_ref()],
        &PROGRAM_ID,
    );

    let data = config_entry_bytes(bump, 5);
    provider
        .set_account(&config_entry_pda, data, &PROGRAM_ID, 10_000_000)
        .expect("inject config_entry fixture");

    build_touch_config_entry_bare_bump(
        &provider,
        PROGRAM_ID,
        TouchConfigEntryBareBumpAccounts {
            config_program_id,
            config_entry: config_entry_pda,
        },
    )
    .send_and_confirm()
    .expect(
        "touch_config_entry_bare_bump should succeed — bare bump, verify-only, \
         seed referencing a plain UncheckedAccount sibling field via .address()",
    );

    let raw = provider
        .get_account_data(&config_entry_pda)
        .expect("config_entry should be readable after touch");
    assert_eq!(config_entry_value(&raw), 6, "touch should have incremented value");
}

/// Same seed shape as `bare_bump_verify_with_unchecked_account_seed_reference`,
/// but the instruction also takes a `u128` arg ahead of the bare-bump
/// account check — matching `pump_fees::get_fees`'s exact arg shape
/// (`Bool, u128, u64, Bool` before its `UncheckedAccount`-seeded, bare-bump
/// `fee_config` account). Isolates whether combining instruction-arg parsing
/// (particularly a `u128`, given this framework's two independent
/// arg-wire-format parsers) with this seed shape breaks the seeds check —
/// something no other passing seed-shape test exercises.
#[test]
fn bare_bump_verify_with_unchecked_account_seed_reference_and_ix_args() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let config_program_id = Keypair::new().address();
    let (config_entry_pda, bump) = Address::find_program_address(
        &[SEED_CONFIG_ENTRY, config_program_id.as_ref()],
        &PROGRAM_ID,
    );

    let data = config_entry_bytes(bump, 5);
    provider
        .set_account(&config_entry_pda, data, &PROGRAM_ID, 10_000_000)
        .expect("inject config_entry fixture");

    build_touch_config_entry_bare_bump_with_args(
        &provider,
        PROGRAM_ID,
        Bool::from(false),
        500_000_000u128,
        0u64,
        Bool::from(false),
        TouchConfigEntryBareBumpWithArgsAccounts {
            config_program_id,
            config_entry: config_entry_pda,
        },
    )
    .send_and_confirm()
    .expect(
        "touch_config_entry_bare_bump_with_args should succeed — same seed shape as \
         the args-free version, but with get_fees's exact ix-arg shape ahead of it",
    );

    let raw = provider
        .get_account_data(&config_entry_pda)
        .expect("config_entry should be readable after touch");
    assert_eq!(config_entry_value(&raw), 6, "touch should have incremented value");
}

fn with_args_instruction_data_and_accounts(
    provider: &NaclacProvider,
) -> (Vec<u8>, Vec<(AccountMeta, &'static str)>) {
    let config_program_id = Keypair::new().address();
    let (config_entry_pda, bump) = Address::find_program_address(
        &[SEED_CONFIG_ENTRY, config_program_id.as_ref()],
        &PROGRAM_ID,
    );
    provider
        .set_account(
            &config_entry_pda,
            config_entry_bytes(bump, 5),
            &PROGRAM_ID,
            10_000_000,
        )
        .expect("inject config_entry fixture");

    let instruction = build_touch_config_entry_bare_bump_with_args(
        provider,
        PROGRAM_ID,
        Bool::from(false),
        500_000_000u128,
        0u64,
        Bool::from(false),
        TouchConfigEntryBareBumpWithArgsAccounts {
            config_program_id,
            config_entry: config_entry_pda,
        },
    )
    .build_instruction();
    let accounts = instruction
        .accounts
        .iter()
        .map(|meta| {
            let address = Address::new_from_array(meta.pubkey.to_bytes());
            let account = if meta.is_writable {
                AccountMeta::new(address, meta.is_signer)
            } else {
                AccountMeta::new_readonly(address, meta.is_signer)
            };
            (account, "account")
        })
        .collect();
    (instruction.data, accounts)
}

fn send_raw_instruction(
    provider: &NaclacProvider,
    data: Vec<u8>,
    accounts: &[(AccountMeta, &'static str)],
) -> Result<NaclacTransactionMetadata, NaclacClientError> {
    provider
        .expire_blockhash()
        .expect("Failed to expire the blockhash");
    let mut builder = InstructionBuilder::new(provider, PROGRAM_ID, data);
    for (meta, name) in accounts {
        builder = builder.account(meta.clone(), name);
    }
    builder.send_and_confirm()
}

/// An instruction whose data ends before its last fixed-width argument is
/// rejected with `InvalidInstructionData` at every truncation length, in
/// every layout.
#[test]
fn instruction_data_shorter_than_the_fixed_arguments_is_rejected() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
    let (data, accounts) = with_args_instruction_data_and_accounts(&provider);

    const ARGUMENT_BYTES: usize = 1 + 16 + 8 + 1;
    let discriminator_len = data.len() - ARGUMENT_BYTES;
    for len in discriminator_len..data.len() {
        let result = send_raw_instruction(&provider, data[..len].to_vec(), &accounts);
        assert_custom_code(result, 10012);
    }
    send_raw_instruction(&provider, data, &accounts)
        .expect("the complete instruction data should still succeed");
}

/// A `Bool` argument byte other than 0 or 1 is rejected with
/// `InvalidInstructionData`, whether it is the first or the last argument.
#[test]
fn an_invalid_bool_argument_byte_is_rejected() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
    let (data, accounts) = with_args_instruction_data_and_accounts(&provider);

    const ARGUMENT_BYTES: usize = 1 + 16 + 8 + 1;
    let first_bool = data.len() - ARGUMENT_BYTES;
    let last_bool = data.len() - 1;
    for position in [first_bool, last_bool] {
        let mut invalid = data.clone();
        invalid[position] = 2;
        let result = send_raw_instruction(&provider, invalid, &accounts);
        assert_custom_code(result, 10012);
    }
}

/// The one remaining structural difference from `get_fees.rs`: that
/// account is verify-only *and never `mut`* (a plain read), whereas every
/// other seed-shape test so far marks the account `mut` so it can write to
/// it. Isolates whether a non-`mut`, bare-bump, `UncheckedAccount`-seeded
/// account being only read (never written) — with the same ix-arg shape —
/// changes how/when the seeds check runs.
#[test]
fn read_only_bare_bump_verify_with_unchecked_account_seed_reference() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let config_program_id = Keypair::new().address();
    let (config_entry_pda, bump) = Address::find_program_address(
        &[SEED_CONFIG_ENTRY, config_program_id.as_ref()],
        &PROGRAM_ID,
    );

    let data = config_entry_bytes(bump, 42);
    provider
        .set_account(&config_entry_pda, data, &PROGRAM_ID, 10_000_000)
        .expect("inject config_entry fixture");

    let result = build_read_config_entry_bare_bump(
        &provider,
        PROGRAM_ID,
        Bool::from(false),
        500_000_000u128,
        0u64,
        Bool::from(false),
        ReadConfigEntryBareBumpAccounts {
            config_program_id,
            config_entry: config_entry_pda,
        },
    )
    .send_and_confirm()
    .expect(
        "read_config_entry_bare_bump should succeed — non-mut, verify-only, bare bump, \
         seed referencing a plain UncheckedAccount sibling field via .address()",
    );

    let value: u64 = *bytemuck::from_bytes(&result.return_data);
    assert_eq!(value, 42, "should read back the injected fixture's value");
}

/// Regression test for the dynamic-seed-`init` canonicalization fix: bare
/// `bump` on a fresh PDA under non-literal seeds used to be a hard
/// `compile_error!` (derive/src/accounts/field/checks's
/// `Some(PdaBump::Auto)` arm reached when `init_config.is_some()`) — no
/// client-supplied bump was trusted, and no on-chain search was allowed
/// either, so there was no way to write this at all. Now the framework runs
/// its own real canonical search (`naclac_lang::prelude::verify_canonical_address`)
/// instead. The client here only ever computes the expected *address* (via
/// `find_program_address`, exactly as any real client already must, since
/// Solana requires every account be listed up front) — no bump is passed in
/// the instruction at all.
#[test]
fn dynamic_seeds_init_bare_bump_establishes_canonical_bump_on_chain() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (registry_pda, registry_bump) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);
    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");

    // Ground truth: the real canonical (address, bump) for this seed prefix,
    // computed off-chain exactly the way a client is expected to.
    let registry_bump_bytes = registry_bump.to_le_bytes();
    let (child_safe_pda, expected_bump) = Address::find_program_address(
        &[SEED_CHILD_SAFE, registry_bump_bytes.as_ref()],
        &PROGRAM_ID,
    );

    build_init_child_safe(
        &provider,
        PROGRAM_ID,
        InitChildSafeAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            child_safe: child_safe_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect(
        "init_child_safe should succeed — bare bump on a fresh dynamic-seed PDA, \
         verified via the framework's own on-chain canonical search rather than \
         a client-supplied bump",
    );

    // Confirms the on-chain search's result actually matches the real
    // canonical algorithm, not just "some off-curve bump that happened to work".
    let raw = provider
        .get_account_data(&child_safe_pda)
        .expect("child_safe account should exist after init_child_safe");
    let stored_bump = raw[8];
    assert_eq!(
        stored_bump, expected_bump,
        "the framework's on-chain search must find the same canonical bump \
         real find_program_address would"
    );
}

/// `init` with a bare `bump` accepts only the canonical PDA of the seeds: an
/// address that is not that PDA is rejected with `ConstraintSeeds`.
#[test]
fn dynamic_seeds_init_bare_bump_rejects_an_address_that_is_not_the_canonical_pda() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (registry_pda, _) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);
    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");

    let (other_pda, _) = Address::find_program_address(&[SEED_CHILD_SAFE], &PROGRAM_ID);
    let result = build_init_child_safe(
        &provider,
        PROGRAM_ID,
        InitChildSafeAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            child_safe: other_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm();
    // `child_safe` is field index 2: 10000 + 2*100 + ConstraintSeeds (6).
    assert_custom_code(result, 10206);
}

/// A PDA field declared before the fields its constraints name: the seed reads
/// `registry`'s data (`registry.bump`) and the `init` payer is `payer`, both
/// declared after it, and a second case uses `registry`'s address. The derive
/// loads the named fields first on every backend, so both inits succeed, each
/// at the PDA the client derived from the same seeds, with the canonical bump
/// stored.
#[test]
fn constraints_may_name_fields_declared_after_them() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (registry_pda, registry_bump) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);
    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");

    let registry_bump_bytes = registry_bump.to_le_bytes();
    let (child_late_pda, child_late_bump) = Address::find_program_address(
        &[SEED_CHILD_LATE, registry_bump_bytes.as_ref()],
        &PROGRAM_ID,
    );
    build_init_child_late(
        &provider,
        PROGRAM_ID,
        InitChildLateAccounts {
            child_late: child_late_pda,
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_child_late should succeed: its seed reads registry.bump, declared after it");
    let raw = provider
        .get_account_data(&child_late_pda)
        .expect("child_late should exist after init_child_late");
    assert_eq!(raw[8], child_late_bump, "the canonical bump must be stored");

    let (entry_late_pda, entry_late_bump) =
        Address::find_program_address(&[SEED_ENTRY_LATE, registry_pda.as_ref()], &PROGRAM_ID);
    build_init_entry_late(
        &provider,
        PROGRAM_ID,
        InitEntryLateAccounts {
            entry_late: entry_late_pda,
            registry: registry_pda,
            payer: provider.payer.address(),
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_entry_late should succeed: its seed uses registry's address, declared after it");
    let raw = provider
        .get_account_data(&entry_late_pda)
        .expect("entry_late should exist after init_entry_late");
    assert_eq!(raw[8], entry_late_bump, "the canonical bump must be stored");
}

/// `seeds = Type::seeds(registry.address())`: the generated helper, the
/// hand-derived PDA and the on-chain check agree, init stores the canonical
/// bump, and a bare `bump` on the existing account accepts the same PDA.
#[test]
fn typed_seeds_from_an_account_address_agree_with_the_generated_helper() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (registry_pda, _) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);
    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");

    let (expected_pda, expected_bump) =
        Address::find_program_address(&[SEED_TYPED_ENTRY, registry_pda.as_ref()], &PROGRAM_ID);
    let (typed_entry_pda, sdk_bump) = get_typed_entry_pda(&PROGRAM_ID, &registry_pda);
    assert_eq!(typed_entry_pda, expected_pda);
    assert_eq!(sdk_bump, expected_bump);

    build_init_typed_entry(
        &provider,
        PROGRAM_ID,
        InitTypedEntryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            typed_entry: typed_entry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_typed_entry should succeed");

    build_touch_typed_entry_bare_bump(
        &provider,
        PROGRAM_ID,
        TouchTypedEntryBareBumpAccounts {
            registry: registry_pda,
            typed_entry: typed_entry_pda,
        },
    )
    .send_and_confirm()
    .expect("touch_typed_entry_bare_bump should succeed on the canonical PDA");

    let raw = provider
        .get_account_data(&typed_entry_pda)
        .expect("typed_entry account should exist");
    assert_eq!(raw[8], expected_bump);
    assert_eq!(&raw[9..41], registry_pda.as_ref());
    assert_eq!(u64::from_le_bytes(raw[41..49].try_into().unwrap()), 1);
}

/// A typed `seeds` call over an address that is not the canonical PDA of its
/// values is rejected with `ConstraintSeeds`.
#[test]
fn typed_seeds_init_rejects_an_address_that_is_not_the_canonical_pda() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (registry_pda, _) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);
    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");

    let (other_pda, _) = Address::find_program_address(&[SEED_CHILD_SAFE], &PROGRAM_ID);
    let result = build_init_typed_entry(
        &provider,
        PROGRAM_ID,
        InitTypedEntryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            typed_entry: other_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm();
    // `typed_entry` is field index 2: 10000 + 2*100 + ConstraintSeeds (6).
    assert_custom_code(result, 10206);
}

/// `seeds = Type::seeds(registry.bump)`: a typed seed read from another
/// account's data agrees with the generated helper and is accepted on-chain.
#[test]
fn typed_seeds_from_an_account_field_agree_with_the_generated_helper() {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");

    let (registry_pda, registry_bump) = Address::find_program_address(&[SEED_REGISTRY], &PROGRAM_ID);
    build_init_registry(
        &provider,
        PROGRAM_ID,
        InitRegistryAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_registry should succeed");

    let registry_bump_bytes = registry_bump.to_le_bytes();
    let (expected_pda, expected_bump) = Address::find_program_address(
        &[SEED_TYPED_CHILD, registry_bump_bytes.as_ref()],
        &PROGRAM_ID,
    );
    let (typed_child_pda, sdk_bump) = get_typed_child_pda(&PROGRAM_ID, registry_bump);
    assert_eq!(typed_child_pda, expected_pda);
    assert_eq!(sdk_bump, expected_bump);

    build_init_typed_child(
        &provider,
        PROGRAM_ID,
        InitTypedChildAccounts {
            payer: provider.payer.address(),
            registry: registry_pda,
            typed_child: typed_child_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_typed_child should succeed");

    let raw = provider
        .get_account_data(&typed_child_pda)
        .expect("typed_child account should exist");
    assert_eq!(raw[8], expected_bump);
    assert_eq!(raw[9], registry_bump);
}
