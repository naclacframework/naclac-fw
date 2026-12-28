use naclac_client::*;
use token_zc_client::{
    fetch_mint_authority, get_mint_authority_pda,
    instructions::{
        build_exercise_checked_calls, build_exercise_lamport_calls,
        ExerciseCheckedCallsAccounts, ExerciseLamportCallsAccounts,
        build_check_remaining_vaults, build_check_remaining_vaults_unchecked,
        CheckRemainingVaultsAccounts, CheckRemainingVaultsUncheckedAccounts,
        build_init_sized_vault, InitSizedVaultAccounts,
        build_check_ata_constraints, build_check_mint_freeze_authority, build_check_vault_constraints, build_check_vault_unchecked,
        build_check_vault_program, build_create_ata, build_create_ata_idempotent, build_create_mint,
        build_create_mint_with_freeze, build_init_mint_authority, build_mint_to_vault,
        build_transfer_tokens, CheckAtaConstraintsAccounts, CheckMintFreezeAuthorityAccounts,
        CheckVaultConstraintsAccounts, CheckVaultUncheckedAccounts, CheckVaultProgramAccounts, CreateAtaAccounts,
        CreateAtaIdempotentAccounts, CreateMintAccounts, CreateMintWithFreezeAccounts,
        InitMintAuthorityAccounts, MintToVaultAccounts, TransferTokensAccounts,
        build_create_mint2022_with_transfer_hook, CreateMint2022WithTransferHookAccounts,
        build_exercise_transfer_checked_with_hook, ExerciseTransferCheckedWithHookAccounts,
        build_mint_to_vault2022, MintToVault2022Accounts,
    },
    types::{CreateMint2022WithTransferHookArgs, PROGRAM_ID},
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

fn read_token_account_amount(provider: &NaclacProvider, address: &Address) -> u64 {
    let data = provider.get_account_data(address).expect("token account should exist");
    u64::from_le_bytes(data[64..72].try_into().unwrap())
}

/// `mint::decimals` + `mint::authority` combined with `init` (real CPI mint
/// creation via `init_cpi.rs`, mirroring `examples/launchpad`), then a real
/// `mint_to`/`transfer` CPI signed by the `mint_authority` PDA — the whole
/// happy path exercising actual SPL Token program logic via litesvm, not a
/// mocked CPI (per `TEST_PLAN.md`'s explicit requirement for this case).
#[test]
fn mint_creation_and_token_cpis_work_end_to_end() {
    let provider = setup();
    let (mint_authority_pda, mint_authority_bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let fetched_authority = fetch_mint_authority(&provider, &mint_authority_pda)
        .expect("mint_authority should be readable");
    assert_eq!(fetched_authority.bump, mint_authority_bump);

    let id: u64 = 0;
    let (mint_pda, _) =
        Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID);

    build_create_mint(
        &provider,
        PROGRAM_ID,
        id,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint should succeed (real CPI mint creation via mint::decimals/mint::authority + init)");

    let mint_account = provider.get_account(&mint_pda).expect("mint account should exist");
    assert_eq!(
        mint_account.owner, TOKEN_PROGRAM_ID,
        "the mint account created via init + mint::* must actually be owned by the token program"
    );
    assert_eq!(mint_account.data[44], 6, "mint::decimals must be reflected in the real SPL mint layout");

    let vault_a = Keypair::new();
    create_token_account(&provider, &vault_a, &mint_pda, &mint_authority_pda)
        .expect("client-side create_token_account for vault_a should succeed");
    let vault_b = Keypair::new();
    create_token_account(&provider, &vault_b, &mint_pda, &mint_authority_pda)
        .expect("client-side create_token_account for vault_b should succeed");

    build_mint_to_vault(
        &provider,
        PROGRAM_ID,
        1_000_000,
        MintToVaultAccounts {
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            vault: vault_a.address(),
            token_program: TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("mint_to_vault should succeed (real mint_to CPI signed by the PDA authority)");

    assert_eq!(read_token_account_amount(&provider, &vault_a.address()), 1_000_000);

    build_transfer_tokens(
        &provider,
        PROGRAM_ID,
        400_000,
        TransferTokensAccounts {
            mint_authority: mint_authority_pda,
            mint: mint_pda,
            from: vault_a.address(),
            to: vault_b.address(),
            token_program: TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("transfer_tokens should succeed (real transfer CPI signed by the PDA authority)");

    assert_eq!(read_token_account_amount(&provider, &vault_a.address()), 600_000);
    assert_eq!(read_token_account_amount(&provider, &vault_b.address()), 400_000);
}

/// `token::mint`/`token::authority` on an existing (non-`init`) account:
/// a vault backed by the wrong mint or owned by the wrong authority is
/// rejected (`ConstraintAddress`). A correctly-matching vault is accepted.
#[test]
fn token_constraint_rejects_wrong_mint_and_wrong_authority() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let id_a: u64 = 10;
    let (mint_a, _) =
        Address::find_program_address(&[b"mint", &id_a.to_le_bytes()], &PROGRAM_ID);
    build_create_mint(
        &provider,
        PROGRAM_ID,
        id_a,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: mint_a,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint (mint_a) should succeed");

    let id_b: u64 = 11;
    let (mint_b, _) =
        Address::find_program_address(&[b"mint", &id_b.to_le_bytes()], &PROGRAM_ID);
    build_create_mint(
        &provider,
        PROGRAM_ID,
        id_b,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: mint_b,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint (mint_b) should succeed");

    let correct_vault = Keypair::new();
    create_token_account(&provider, &correct_vault, &mint_a, &mint_authority_pda)
        .expect("correct_vault creation should succeed");

    let wrong_mint_vault = Keypair::new();
    create_token_account(&provider, &wrong_mint_vault, &mint_b, &mint_authority_pda)
        .expect("wrong_mint_vault creation should succeed");

    let wrong_authority_vault = Keypair::new();
    create_token_account(&provider, &wrong_authority_vault, &mint_a, &provider.payer.address())
        .expect("wrong_authority_vault creation should succeed");

    build_check_vault_constraints(
        &provider,
        PROGRAM_ID,
        CheckVaultConstraintsAccounts {
            mint: mint_a,
            mint_authority: mint_authority_pda,
            vault: correct_vault.address(),
        },
    )
    .send_and_confirm()
    .expect("check_vault_constraints must accept a vault whose mint and authority both match");

    let wrong_mint_result = build_check_vault_constraints(
        &provider,
        PROGRAM_ID,
        CheckVaultConstraintsAccounts {
            mint: mint_a,
            mint_authority: mint_authority_pda,
            vault: wrong_mint_vault.address(),
        },
    )
    .send_and_confirm();
    // `CheckVaultConstraints { mint, mint_authority, vault }` — `vault` is
    // field index 2; `token::mint` mismatch emits `ConstraintTokenMint`
    // (35) -> 10000 + 2*100 + 35 = 10235.
    assert_custom_code(wrong_mint_result, 10235);

    let wrong_authority_result = build_check_vault_constraints(
        &provider,
        PROGRAM_ID,
        CheckVaultConstraintsAccounts {
            mint: mint_a,
            mint_authority: mint_authority_pda,
            vault: wrong_authority_vault.address(),
        },
    )
    .send_and_confirm();
    // `CheckVaultConstraints { mint, mint_authority, vault }` — `vault` is
    // field index 2; `token::authority` mismatch emits `ConstraintTokenAuthority`
    // (36) -> 10000 + 2*100 + 36 = 10236.
    assert_custom_code(wrong_authority_result, 10236);

    // `TokenAccount`'s own baked-in owner check (`Discriminator::validate_account`,
    // `token/src/token.rs`) — distinct from the `token::mint`/
    // `token::authority` byte-comparison checks above, and runs first: it
    // rejects an account not owned by the Token program at all, regardless
    // of what its bytes happen to contain. `provider.payer.address()` is
    // owned by the System program, not the Token program, and — unlike
    // `mint_authority_pda` — isn't already referenced by another field in
    // this same call, so it doesn't also trip
    // `ConstraintDuplicateMutableAccount`.
    let wrong_owner_result = build_check_vault_constraints(
        &provider,
        PROGRAM_ID,
        CheckVaultConstraintsAccounts {
            mint: mint_a,
            mint_authority: mint_authority_pda,
            vault: provider.payer.address(),
        },
    )
    .send_and_confirm();
    // `vault` is field index 2; `ConstraintOwner` (4) -> 10000 + 2*100 + 4 = 10204.
    assert_custom_code(wrong_owner_result, 10204);

    // `TokenAccount`'s raw-layout validation (`validate_token_account_layout`,
    // `token/src/token.rs`) — distinct from both the owner check above
    // and the `token::mint`/`token::authority` byte-comparison checks: a
    // 165-byte, all-zero buffer genuinely owned by the Token program passes
    // the owner check (owner is correct) and has canonical `COption` tags
    // (all-zero == `None`, which is canonical), but its `state` byte (108)
    // is `0` (`Uninitialized`) — a shape the real Token program's
    // `InitializeAccount` would never actually leave on-chain.
    // `provider.set_account` writes ledger state directly (litesvm-only),
    // which is the only way to construct this fixture without a real
    // Token-program instruction to do it for us.
    let uninitialized_vault = Keypair::new();
    provider
        .set_account(&uninitialized_vault.address(), vec![0u8; 165], &TOKEN_PROGRAM_ID, 1_000_000)
        .expect("set_account for uninitialized_vault should succeed");
    let uninitialized_result = build_check_vault_constraints(
        &provider,
        PROGRAM_ID,
        CheckVaultConstraintsAccounts {
            mint: mint_a,
            mint_authority: mint_authority_pda,
            vault: uninitialized_vault.address(),
        },
    )
    .send_and_confirm();
    // `vault` is field index 2; `AccountNotInitialized` (15) -> 10000 + 2*100 + 15 = 10215.
    assert_custom_code(uninitialized_result, 10215);

    // A plain `UncheckedAccount` vault proves nothing about its owner by its type,
    // so the token constraint checks the owner itself: a real token account
    // passes, and an account carrying the same mint and authority bytes but
    // owned by this program instead of the Token program is rejected.
    build_check_vault_unchecked(
        &provider,
        PROGRAM_ID,
        CheckVaultUncheckedAccounts {
            mint: mint_a,
            mint_authority: mint_authority_pda,
            vault: correct_vault.address(),
        },
    )
    .send_and_confirm()
    .expect("check_vault_unchecked must accept a real token account");

    let mut spoofed_bytes = vec![0u8; 165];
    spoofed_bytes[..32].copy_from_slice(mint_a.as_ref());
    spoofed_bytes[32..64].copy_from_slice(mint_authority_pda.as_ref());
    spoofed_bytes[108] = 1;
    let spoofed_vault = Keypair::new();
    provider
        .set_account(&spoofed_vault.address(), spoofed_bytes, &PROGRAM_ID, 1_000_000)
        .expect("set_account for spoofed_vault should succeed");
    let spoofed_result = build_check_vault_unchecked(
        &provider,
        PROGRAM_ID,
        CheckVaultUncheckedAccounts {
            mint: mint_a,
            mint_authority: mint_authority_pda,
            vault: spoofed_vault.address(),
        },
    )
    .send_and_confirm();
    // `vault` is field index 2; `ConstraintOwner` (4) -> 10000 + 2*100 + 4 = 10204.
    assert_custom_code(spoofed_result, 10204);
}

/// `token::mint`/`token::authority` on a `Remaining` list check every item the
/// handler reads, as on a declared field, with the item's slot in the error:
/// `mint` and `mint_authority` are slots 0 and 1, so the items start at 2.
#[test]
fn token_constraints_on_a_remaining_list_check_each_item() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let mut mints = Vec::new();
    for id in [40u64, 41u64] {
        let (mint, _) = Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID);
        build_create_mint(
            &provider,
            PROGRAM_ID,
            id,
            6,
            CreateMintAccounts {
                payer: provider.payer.address(),
                mint,
                mint_authority: mint_authority_pda,
                token_program: TOKEN_PROGRAM_ID,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
        .expect("create_mint should succeed");
        mints.push(mint);
    }
    let (mint_a, mint_b) = (mints[0], mints[1]);

    let vault = |mint: &Address, owner: &Address| {
        let keypair = Keypair::new();
        create_token_account(&provider, &keypair, mint, owner)
            .expect("token account creation should succeed");
        keypair.address()
    };
    let correct_a = vault(&mint_a, &mint_authority_pda);
    let correct_b = vault(&mint_a, &mint_authority_pda);
    let wrong_mint = vault(&mint_b, &mint_authority_pda);
    let wrong_authority = vault(&mint_a, &provider.payer.address());

    let item = |address: Address| AccountMeta {
        address,
        is_signer: false,
        is_writable: false,
    };
    let typed = |vaults: Vec<Address>| CheckRemainingVaultsAccounts {
        mint: mint_a,
        mint_authority: mint_authority_pda,
        vaults: vaults.into_iter().map(item).collect(),
    };
    let check_typed = |vaults: Vec<Address>| {
        build_check_remaining_vaults(&provider, PROGRAM_ID, typed(vaults)).send_and_confirm()
    };

    check_typed(vec![correct_a, correct_b])
        .expect("every vault of the right mint and authority passes");
    // `ConstraintTokenMint` (35) at slot 3: 10000 + 3*100 + 35.
    assert_custom_code(check_typed(vec![correct_a, wrong_mint]), 10335);
    // `ConstraintTokenAuthority` (36) at slot 2: 10000 + 2*100 + 36.
    assert_custom_code(check_typed(vec![wrong_authority]), 10236);
    // `TokenAccount`'s own owner check, before the `token::` keys: `ConstraintOwner` (4).
    assert_custom_code(check_typed(vec![provider.payer.address()]), 10204);

    let check_unchecked = |vaults: Vec<Address>| {
        build_check_remaining_vaults_unchecked(
            &provider,
            PROGRAM_ID,
            CheckRemainingVaultsUncheckedAccounts {
                mint: mint_a,
                mint_authority: mint_authority_pda,
                vaults: vaults.into_iter().map(item).collect(),
            },
        )
        .send_and_confirm()
    };

    check_unchecked(vec![correct_a]).expect("a real token account passes the `token::` keys");
    // The same mint and authority bytes in an account this program owns: the
    // `token::` check requires a Token-program owner, `ConstraintOwner` (4).
    let mut spoofed_bytes = vec![0u8; 165];
    spoofed_bytes[..32].copy_from_slice(mint_a.as_ref());
    spoofed_bytes[32..64].copy_from_slice(mint_authority_pda.as_ref());
    spoofed_bytes[108] = 1;
    let spoofed = Keypair::new();
    provider
        .set_account(&spoofed.address(), spoofed_bytes, &PROGRAM_ID, 1_000_000)
        .expect("set_account for the spoofed vault should succeed");
    assert_custom_code(check_unchecked(vec![spoofed.address()]), 10204);
}

/// `token::token_program`: validates an existing account's owning program against
/// an expected `Program<Token>` field
/// (checked when the field loads). A real SPL token account genuinely owned
/// by the Token program is accepted; an account owned by our own program (the
/// `mint_authority` PDA) is rejected with `NaclacError::ProgramIdMismatch`, a
/// different error variant from the `ConstraintTokenMint` and
/// `ConstraintTokenAuthority` that `token::mint` and `token::authority` return.
#[test]
fn token_program_constraint_rejects_wrong_owning_program() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let id: u64 = 50;
    let (mint_pda, _) =
        Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID);
    build_create_mint(
        &provider,
        PROGRAM_ID,
        id,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint should succeed");

    let real_vault = Keypair::new();
    create_token_account(&provider, &real_vault, &mint_pda, &mint_authority_pda)
        .expect("real_vault creation should succeed");

    build_check_vault_program(
        &provider,
        PROGRAM_ID,
        CheckVaultProgramAccounts {
            token_program: TOKEN_PROGRAM_ID,
            vault: real_vault.address(),
        },
    )
    .send_and_confirm()
    .expect("check_vault_program must accept a vault genuinely owned by the Token program");

    let wrong_program_result = build_check_vault_program(
        &provider,
        PROGRAM_ID,
        CheckVaultProgramAccounts {
            token_program: TOKEN_PROGRAM_ID,
            // Owned by our own program, not the Token program.
            vault: mint_authority_pda,
        },
    )
    .send_and_confirm();
    // `CheckVaultProgram { token_program, vault }` — `vault` is field index
    // 1; `token::token_program` mismatch emits `ProgramIdMismatch` (9):
    // 10000 + 1*100 + 9 = 10109.
    assert_custom_code(wrong_program_result, 10109);
}

/// `mint::freeze_authority`, both code paths: (a) combined with `init`
/// (`create_mint_with_freeze`, a real CPI-based mint creation setting the
/// freeze authority — `init_cpi.rs`'s freeze-authority branch, previously
/// unexercised since `create_mint` only ever set
/// `mint::decimals`/`mint::authority`), and (b) on an existing account
/// (`check_mint_freeze_authority`, `security.rs`'s raw SPL `Mint` byte-layout
/// read at `[46..50]`/`[50..82]`). A matching freeze authority is accepted;
/// a mismatched one is rejected with `NaclacError::ConstraintAddress`; a
/// mint that never had a freeze authority set at all (the original
/// `create_mint`'s mint) is rejected with `NaclacError::Unauthorized` —
/// deliberately distinct error variants, confirmed by reading the codegen
/// directly rather than assumed.
#[test]
fn mint_freeze_authority_distinguishes_missing_and_wrong_authority() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    // Mint with no freeze authority at all (the original `create_mint`).
    let no_freeze_id: u64 = 60;
    let (no_freeze_mint, _) =
        Address::find_program_address(&[b"mint", &no_freeze_id.to_le_bytes()], &PROGRAM_ID);
    build_create_mint(
        &provider,
        PROGRAM_ID,
        no_freeze_id,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: no_freeze_mint,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint (no freeze authority) should succeed");

    // Mint with a real freeze authority set at creation time.
    let freeze_id: u64 = 61;
    let (freeze_mint, _) =
        Address::find_program_address(&[b"mint", &freeze_id.to_le_bytes()], &PROGRAM_ID);
    build_create_mint_with_freeze(
        &provider,
        PROGRAM_ID,
        freeze_id,
        6,
        CreateMintWithFreezeAccounts {
            payer: provider.payer.address(),
            mint: freeze_mint,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect(
        "create_mint_with_freeze should succeed (real CPI mint creation via \
         mint::decimals/mint::authority/mint::freeze_authority + init)",
    );

    build_check_mint_freeze_authority(
        &provider,
        PROGRAM_ID,
        CheckMintFreezeAuthorityAccounts {
            mint: freeze_mint,
            freeze_authority: mint_authority_pda,
        },
    )
    .send_and_confirm()
    .expect("check_mint_freeze_authority must accept the matching freeze authority");

    let stranger = Keypair::new();
    let wrong_authority_result = build_check_mint_freeze_authority(
        &provider,
        PROGRAM_ID,
        CheckMintFreezeAuthorityAccounts {
            mint: freeze_mint,
            freeze_authority: stranger.address(),
        },
    )
    .send_and_confirm();
    // `CheckMintFreezeAuthority { freeze_authority, mint }` — `mint` is
    // field index 1; a mismatched (but present) freeze authority emits
    // `ConstraintMintFreezeAuthority` (39) -> 10000 + 1*100 + 39 = 10139.
    assert_custom_code(wrong_authority_result, 10139);

    let missing_authority_result = build_check_mint_freeze_authority(
        &provider,
        PROGRAM_ID,
        CheckMintFreezeAuthorityAccounts {
            mint: no_freeze_mint,
            freeze_authority: mint_authority_pda,
        },
    )
    .send_and_confirm();
    // `CheckMintFreezeAuthority { freeze_authority, mint }` — `mint` is
    // field index 1; no freeze authority set at all (COption discriminant
    // absent) emits `Unauthorized` (21) -> 10000 + 1*100 + 21 = 10121.
    assert_custom_code(missing_authority_result, 10121);
}

/// `AssociatedTokenCpi::create` — a real CPI to the Associated Token
/// Program (already preloaded by `LiteSVM::new()` by default, no
/// `.add_program()` needed) via `create_ata`'s manual CPI call in its
/// instruction body (same convention as `mint_to_vault`/`transfer_tokens`,
/// not a macro-level `#[account(...)]` constraint). Derives the real ATA
/// address off-chain (mirroring `naclac_client::create_ata_with_program`'s
/// own `Address::find_program_address(&[owner, token_program, mint],
/// ASSOCIATED_TOKEN_PROGRAM_ID)` derivation), calls `create_ata`, then
/// fetches the resulting account's raw bytes and confirms it deserializes as
/// a valid SPL token account with `mint` (bytes `[0..32]`) and `owner`
/// (bytes `[32..64]`) set correctly — proving the CPI genuinely created a
/// real, correctly-owned token account, not just that the instruction
/// didn't error.
#[test]
fn create_ata_creates_a_real_associated_token_account() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let id: u64 = 70;
    let (mint_pda, _) =
        Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID);

    build_create_mint(
        &provider,
        PROGRAM_ID,
        id,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint should succeed");

    // A distinct keypair, not `provider.payer` itself: Solana collapses a
    // pubkey repeated across multiple account slots in one transaction into
    // a single writable meta if any occurrence requests `mut` — reusing the
    // payer's own address as `owner` here would silently alias `owner` onto
    // the same writable slot as `payer` (`#[account(mut)]`), which naclac's
    // `ConstraintDuplicateMutableAccount` check correctly rejects (a
    // runtime-only concern — which accounts share a pubkey depends on what's
    // actually passed into a given invocation, not on the struct's shape, so
    // this can never be caught at compile time).
    let owner = Keypair::new().address();
    let (ata_address, _ata_bump) = Address::find_program_address(
        &[owner.as_ref(), TOKEN_PROGRAM_ID.as_ref(), mint_pda.as_ref()],
        &ASSOCIATED_TOKEN_PROGRAM_ID,
    );

    build_create_ata(
        &provider,
        PROGRAM_ID,
        CreateAtaAccounts {
            payer: provider.payer.address(),
            owner,
            mint: mint_pda,
            associated_token: ata_address,
            system_program: Address::default(),
            token_program: TOKEN_PROGRAM_ID,
            associated_token_program: ASSOCIATED_TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("create_ata should succeed (real CPI to the Associated Token Program)");

    let ata_account = provider
        .get_account(&ata_address)
        .expect("the associated token account should now exist");
    assert_eq!(
        ata_account.owner, TOKEN_PROGRAM_ID,
        "the ATA created via the Associated Token Program CPI must be owned by the Token program"
    );

    let data = &ata_account.data;
    assert_eq!(
        &data[0..32],
        mint_pda.as_ref(),
        "the ATA's raw `mint` field must match the mint it was created for"
    );
    assert_eq!(
        &data[32..64],
        owner.as_ref(),
        "the ATA's raw `owner` field must match the wallet it was created for"
    );
}

/// `create_ata_idempotent` (`init_if_needed` + `associated_token::mint`/
/// `::authority`) — first call creates the ATA exactly like `create_ata`;
/// the second call against the same already-existing ATA must succeed as a
/// no-op (`CreateIdempotent`), unlike `create_ata`'s strict `init`, which
/// reverts with `AccountAlreadyInitialized` on a repeat call.
#[test]
fn create_ata_idempotent_is_a_noop_on_second_call() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let id: u64 = 71;
    let (mint_pda, _) =
        Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID);

    build_create_mint(
        &provider,
        PROGRAM_ID,
        id,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint should succeed");

    let owner = Keypair::new().address();
    let (ata_address, _ata_bump) = Address::find_program_address(
        &[owner.as_ref(), TOKEN_PROGRAM_ID.as_ref(), mint_pda.as_ref()],
        &ASSOCIATED_TOKEN_PROGRAM_ID,
    );

    let ata_accounts = || CreateAtaIdempotentAccounts {
        payer: provider.payer.address(),
        owner,
        mint: mint_pda,
        associated_token: ata_address,
        system_program: Address::default(),
        token_program: TOKEN_PROGRAM_ID,
        associated_token_program: ASSOCIATED_TOKEN_PROGRAM_ID,
    };

    build_create_ata_idempotent(&provider, PROGRAM_ID, ata_accounts())
        .send_and_confirm()
        .expect("create_ata_idempotent should succeed on first call (creates the ATA)");

    let data_after_first = provider
        .get_account(&ata_address)
        .expect("the associated token account should now exist")
        .data;

    // A new blockhash, so the second transaction isn't byte-identical to the
    // first (an identical tx sent twice in the same blockhash window is
    // rejected as `AlreadyProcessed` regardless of program logic).
    provider
        .expire_blockhash()
        .expect("expiring the blockhash should succeed");
    build_create_ata_idempotent(&provider, PROGRAM_ID, ata_accounts())
        .send_and_confirm()
        .expect("create_ata_idempotent should succeed on second call (no-op, ATA already exists)");

    let data_after_second = provider
        .get_account(&ata_address)
        .expect("the associated token account should still exist")
        .data;

    assert_eq!(
        data_after_first, data_after_second,
        "a repeat idempotent call must not change the ATA's data"
    );
}

/// `associated_token::mint`/`::authority`/`::bump` on an existing account: the
/// real ATA with its bump passes, a wrong bump fails with `ConstraintSeeds`, and
/// so does a token account with the same mint and owner at another address.
#[test]
fn check_ata_constraints_validates_mint_authority_and_pda_bump() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);

    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let id: u64 = 90;
    let (mint_pda, _) =
        Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID);

    build_create_mint(
        &provider,
        PROGRAM_ID,
        id,
        6,
        CreateMintAccounts {
            payer: provider.payer.address(),
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint should succeed");

    let owner = Keypair::new().address();
    let (ata_address, ata_bump) = Address::find_program_address(
        &[owner.as_ref(), TOKEN_PROGRAM_ID.as_ref(), mint_pda.as_ref()],
        &ASSOCIATED_TOKEN_PROGRAM_ID,
    );

    build_create_ata(
        &provider,
        PROGRAM_ID,
        CreateAtaAccounts {
            payer: provider.payer.address(),
            owner,
            mint: mint_pda,
            associated_token: ata_address,
            system_program: Address::default(),
            token_program: TOKEN_PROGRAM_ID,
            associated_token_program: ASSOCIATED_TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("create_ata should succeed");

    build_check_ata_constraints(
        &provider,
        PROGRAM_ID,
        ata_bump,
        CheckAtaConstraintsAccounts {
            mint: mint_pda,
            owner,
            associated_token: ata_address,
            token_program: TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("check_ata_constraints must accept the real ATA at its correct bump");

    let wrong_bump_result = build_check_ata_constraints(
        &provider,
        PROGRAM_ID,
        ata_bump.wrapping_sub(1),
        CheckAtaConstraintsAccounts {
            mint: mint_pda,
            owner,
            associated_token: ata_address,
            token_program: TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm();
    // `CheckAtaConstraints { mint, owner, associated_token, token_program }`
    // — `associated_token` is field index 2; a bump mismatch fails the PDA
    // hash-and-compare with `ConstraintSeeds` (6) -> 10000 + 200 + 6 = 10206.
    assert_custom_code(wrong_bump_result, 10206);

    let spoofed_vault = Keypair::new();
    create_token_account(&provider, &spoofed_vault, &mint_pda, &owner)
        .expect("client-side create_token_account for spoofed_vault should succeed");

    let spoofed_result = build_check_ata_constraints(
        &provider,
        PROGRAM_ID,
        ata_bump,
        CheckAtaConstraintsAccounts {
            mint: mint_pda,
            owner,
            associated_token: spoofed_vault.address(),
            token_program: TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm();
    // Same mint/owner data as the real ATA, but not the canonical PDA for
    // (owner, token_program, mint) — must still be rejected on the address
    // recomputation, same `ConstraintSeeds` (6) -> 10206.
    assert_custom_code(spoofed_result, 10206);
}

/// A token program, a mint's extensions, and the length its token accounts need.
type SizingCase<'a> = (Address, &'a [(u16, usize)], usize);

/// An initialized 6-decimal mint, followed by zero-valued extensions of the given
/// `(type, value length)`, padded as Token-2022 pads a mint that would have a multisig's length.
fn mint_bytes_with(extensions: &[(u16, usize)]) -> Vec<u8> {
    let mut data = vec![0u8; 82];
    data[0] = 1;
    data[44] = 6;
    data[45] = 1;
    if extensions.is_empty() {
        return data;
    }
    data.resize(165, 0);
    data.push(1);
    for &(extension_type, len) in extensions {
        data.extend_from_slice(&extension_type.to_le_bytes());
        data.extend_from_slice(&(len as u16).to_le_bytes());
        data.resize(data.len() + len, 0);
    }
    if data.len() == 355 {
        data.extend_from_slice(&[0, 0]);
    }
    data
}

#[test]
fn a_token_account_is_created_at_the_length_its_mint_requires() {
    let provider = setup();
    let transfer_fee = (1, 108);
    let non_transferable = (9, 0);
    let transfer_hook = (14, 64);
    let metadata_pointer = (18, 64);
    let pausable = (26, 33);
    let delegate = (12, 32);
    let all = [transfer_fee, non_transferable, transfer_hook, pausable];
    let padded = [transfer_fee, delegate, non_transferable, pausable];
    let cases: [SizingCase<'_>; 9] = [
        (TOKEN_PROGRAM_ID, &[], 165),
        (TOKEN_2022_PROGRAM_ID, &[], 165),
        (TOKEN_2022_PROGRAM_ID, &[metadata_pointer], 165),
        (TOKEN_2022_PROGRAM_ID, &[transfer_fee], 178),
        (TOKEN_2022_PROGRAM_ID, &[non_transferable], 174),
        (TOKEN_2022_PROGRAM_ID, &[transfer_hook], 171),
        (TOKEN_2022_PROGRAM_ID, &[pausable], 170),
        (TOKEN_2022_PROGRAM_ID, &all, 195),
        (TOKEN_2022_PROGRAM_ID, &padded, 190),
    ];

    for (token_program, extensions, expected_len) in cases {
        let mint = Keypair::new().address();
        provider
            .set_account(&mint, mint_bytes_with(extensions), &token_program, 10_000_000)
            .expect("set_account for the mint should succeed");
        let (sized_vault, _) =
            Address::find_program_address(&[b"sized_vault", mint.as_ref()], &PROGRAM_ID);

        build_init_sized_vault(
            &provider,
            PROGRAM_ID,
            InitSizedVaultAccounts {
                payer: provider.payer.address(),
                mint,
                sized_vault,
                token_program,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
        .unwrap_or_else(|e| panic!("init of a vault for {extensions:?} failed: {e:?}"));

        let data = provider.get_account_data(&sized_vault).expect("the vault should exist");
        assert_eq!(data.len(), expected_len, "vault length for {extensions:?}");
        assert_eq!(data[108], 1, "the vault should be initialized for {extensions:?}");
    }
}


/// `mint_to_checked`, `approve_checked` and `burn_checked` on both token programs, and the token
/// program's rejection of decimals that are not the mint's.
#[test]
fn checked_calls_work_on_both_token_programs_and_reject_wrong_decimals() {
    let provider = setup();
    let authority = provider.payer.address();

    for token_program in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
        let mint = Keypair::new();
        naclac_client::utils::create_mint_with_program(
            &provider,
            &mint,
            &authority,
            6,
            &token_program,
        )
        .expect("the mint should be created");
        let vault = Keypair::new();
        naclac_client::utils::create_token_account_with_program(
            &provider,
            &vault,
            &mint.address(),
            &authority,
            &token_program,
        )
        .expect("the vault should be created");
        let delegate = Keypair::new().address();

        let call = |decimals: u8| {
            build_exercise_checked_calls(
                &provider,
                PROGRAM_ID,
                decimals,
                ExerciseCheckedCallsAccounts {
                    authority,
                    mint: mint.address(),
                    vault: vault.address(),
                    delegate,
                    token_program,
                },
            )
            .send_and_confirm()
        };
        assert_custom_code(call(5), 18);
        call(6).expect("the mint's own decimals should be accepted");

        let data = provider
            .get_account_data(&vault.address())
            .expect("the vault should exist");
        assert_eq!(read_token_account_amount(&provider, &vault.address()), 400);
        assert_eq!(data[72..76], [1, 0, 0, 0]);
        assert_eq!(data[76..108], delegate.to_bytes());
        assert_eq!(data[121..129], 200u64.to_le_bytes());
    }
}

#[test]
fn unwrap_and_withdraw_excess_lamports_move_the_sol_out() {
    let provider = setup();
    let authority = provider.payer.address();
    let native_mint = Address::from_str_const("So11111111111111111111111111111111111111112");
    let rent = provider
        .get_minimum_balance_for_rent_exemption(165)
        .expect("rent should be readable");

    let mint = Keypair::new();
    create_mint(&provider, &mint, &authority, 6).expect("the mint should be created");
    let vault = Keypair::new();
    create_token_account(&provider, &vault, &mint.address(), &authority)
        .expect("the vault should be created");
    let wrapped = Keypair::new();
    create_token_account(&provider, &wrapped, &native_mint, &authority)
        .expect("the wrapped SOL account should be created");
    provider
        .set_account_lamports(&wrapped.address(), rent + 1_000_000)
        .expect("the wrapped SOL account should be funded");
    provider
        .set_account_lamports(&vault.address(), rent + 5_000)
        .expect("the vault should be overfunded");
    let destination = Keypair::new().address();
    provider
        .airdrop(&destination, 1_000_000_000)
        .expect("the destination should be funded");

    build_exercise_lamport_calls(
        &provider,
        PROGRAM_ID,
        300_000,
        ExerciseLamportCallsAccounts {
            authority,
            wrapped: wrapped.address(),
            vault: vault.address(),
            destination,
            token_program: TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("both lamport calls should succeed");

    let lamports = |address: &Address| {
        provider
            .get_account(address)
            .expect("the account should exist")
            .lamports
    };
    assert_eq!(lamports(&destination), 1_000_000_000 + 1_000_000 + 5_000);
    assert_eq!(lamports(&wrapped.address()), rent);
    assert_eq!(lamports(&vault.address()), rent);
    assert_eq!(read_token_account_amount(&provider, &wrapped.address()), 0);
}

fn load_hook_program(provider: &NaclacProvider, program_id: &Address) {
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let so_path =
        naclac_client::workspace_deploy_dir(&workspace_root).join("test_transfer_hook.so");

    provider
        .add_program(program_id, so_path.to_str().unwrap())
        .expect("Failed to load test_transfer_hook program binary");
}

/// `transfer_checked_with_hook` against real Token-2022 and a deployed hook program
/// (`tests/token/programs/test_transfer_hook`): the transfer needs the account the hook
/// declares, and the hook's log line shows that it ran.
#[test]
fn transfer_checked_with_hook_invokes_the_real_hook_program() {
    let provider = setup();
    let (mint_authority_pda, _bump) = get_mint_authority_pda(&PROGRAM_ID);
    build_init_mint_authority(
        &provider,
        PROGRAM_ID,
        InitMintAuthorityAccounts {
            payer: provider.payer.address(),
            mint_authority: mint_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_mint_authority should succeed");

    let hook_program_id = Keypair::new().address();
    load_hook_program(&provider, &hook_program_id);

    let id: u64 = 400;
    let (mint_pda, _) =
        Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID);

    build_create_mint2022_with_transfer_hook(
        &provider,
        PROGRAM_ID,
        CreateMint2022WithTransferHookArgs {
            id,
            decimals: 6,
            hook_program_id,
        },
        CreateMint2022WithTransferHookAccounts {
            payer: provider.payer.address(),
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            token_program: TOKEN_2022_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("create_mint2022_with_transfer_hook should succeed");

    let validate_state_pda =
        spl_transfer_hook_interface::get_extra_account_metas_address(&mint_pda, &hook_program_id);

    // The hook program fails unless this extra account reaches it as writable. Its
    // "authority" below only has to sign, and is unrelated to `TransferHook.authority`.
    let noted = Keypair::new().address();
    let noted_meta =
        spl_tlv_account_resolution::account::ExtraAccountMeta::new_with_pubkey(&noted, false, true)
            .expect("a fixed-address extra account");
    let hook_init_authority = Keypair::new();
    transfer_sol(&provider, &hook_init_authority.address(), 10_000_000)
        .expect("funding hook_init_authority should succeed");
    let mut init_metas_ix = spl_transfer_hook_interface::instruction::initialize_extra_account_meta_list(
        &hook_program_id,
        &validate_state_pda,
        &mint_pda,
        &hook_init_authority.address(),
        &[noted_meta],
    );
    // The interface spec only requires this account as `[s]` (a signer),
    // but this test's hook program also uses it as the `CreateAccount` fee
    // payer for the `ExtraAccountMetaList` PDA, which requires it `[w]` too
    // — the library builder doesn't know that implementation choice, so
    // the writable flag is added here.
    init_metas_ix.accounts[2].is_writable = true;
    let payer_pubkey = provider.payer.pubkey();
    let recent_blockhash = provider.get_latest_blockhash().expect("blockhash");
    let v0_msg = solana_message::v0::Message::try_compile(
        &payer_pubkey,
        &[init_metas_ix],
        &[],
        recent_blockhash,
    )
    .expect("failed to compile v0 message for InitializeExtraAccountMetaList");
    let versioned_message = solana_message::VersionedMessage::V0(v0_msg);
    let tx = VersionedTransaction::try_new(
        versioned_message,
        &[&*provider.payer, &hook_init_authority],
    )
    .expect("failed to sign InitializeExtraAccountMetaList transaction");
    provider
        .send_transaction(&tx, None)
        .expect("InitializeExtraAccountMetaList should succeed against the real hook program");

    // `TransferHookAccount` (1-byte value) is auto-attached to every token
    // account of a `TransferHook` mint: 165 + 1 (AccountType) + 4 (TLV
    // header) + 1 = 171.
    const VAULT_WITH_TRANSFER_HOOK_ACCOUNT_SPACE: usize = 165 + 1 + 4 + 1;
    let source = Keypair::new();
    utils::create_token_account_with_program_and_space(
        &provider,
        &source,
        &mint_pda,
        &mint_authority_pda,
        &TOKEN_2022_PROGRAM_ID,
        VAULT_WITH_TRANSFER_HOOK_ACCOUNT_SPACE,
    )
    .expect("source vault creation should succeed");
    let destination = Keypair::new();
    utils::create_token_account_with_program_and_space(
        &provider,
        &destination,
        &mint_pda,
        &mint_authority_pda,
        &TOKEN_2022_PROGRAM_ID,
        VAULT_WITH_TRANSFER_HOOK_ACCOUNT_SPACE,
    )
    .expect("destination vault creation should succeed");

    build_mint_to_vault2022(
        &provider,
        PROGRAM_ID,
        1_000_000,
        MintToVault2022Accounts {
            mint: mint_pda,
            mint_authority: mint_authority_pda,
            vault: source.address(),
            token_program: TOKEN_2022_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("mint_to_vault2022 should succeed");

    let transfer = |hook_accounts: Vec<AccountMeta>| {
        build_exercise_transfer_checked_with_hook(
            &provider,
            PROGRAM_ID,
            400_000,
            6,
            ExerciseTransferCheckedWithHookAccounts {
                mint_authority: mint_authority_pda,
                mint: mint_pda,
                source: source.address(),
                destination: destination.address(),
                hook_program: hook_program_id,
                token_program: TOKEN_2022_PROGRAM_ID,
                hook_accounts,
            },
        )
        .send_and_confirm()
    };

    let validation = AccountMeta::new_readonly(validate_state_pda, false);
    assert!(
        transfer(vec![validation.clone()]).is_err(),
        "Token-2022 must refuse the transfer without the account the hook declares"
    );

    let result = transfer(vec![AccountMeta::new(noted, false), validation]).expect(
        "exercise_transfer_checked_with_hook should succeed end-to-end against real \
         Token-2022 and the real hook program",
    );

    assert!(
        result.logs.iter().any(|line| line.contains("test_transfer_hook: Execute amount=400000")),
        "the real hook program's own log line must appear in the transaction logs, proving \
         Token-2022 actually CPI'd into it during the transfer — logs were: {:?}",
        result.logs
    );
}
