//! Unit tests for `src/accounts/field/builtin_namespaces/creation.rs`.

use crate::accounts::field::{init_cpi::generate_init_cpi, parser::parse_struct_fields};

const PRELUDE: &str = "naclac_lang::prelude::";

/// The creation code of the first field.
fn init_code(fields: &str) -> String {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let parsed = parse_struct_fields(named).unwrap();
    if let Some(error) = &parsed[0].parse_error {
        panic!("{error}");
    }
    generate_init_cpi(&parsed[0], &parsed)
        .to_string()
        .replace(' ', "")
}

/// The creation code of a mint with the keys `extensions`, next to the fields `others`.
fn mint_code(extensions: &str, others: &str) -> String {
    init_code(&format!(
        "#[account(init, payer = payer, mint(decimals = 6, authority = payer, {extensions}))]
         mint: Account<Mint>,
         #[account(mut)] payer: Signer,
         {others}
         token_program: Program<Token2022>,
         system_program: Program<System>"
    ))
}

const METADATA: &str = "metadata(name = NAME, symbol = SYMBOL, uri = URI, update_authority = KEY)";

fn metadata(update_authority: &str) -> String {
    METADATA.replace("KEY", update_authority)
}

fn assert_in_order(code: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let found = code[from..].find(part);
        let found = found.unwrap_or_else(|| panic!("`{part}` is missing or too early in\n{code}"));
        from += found + part.len();
    }
}

/// Asserts that `code` is a compile error whose message contains `expected`.
fn assert_rejected(code: &str, expected: &str) {
    assert!(code.contains("compile_error!"), "{code}");
    assert!(code.contains(&expected.replace(' ', "")), "{code}");
}

#[test]
fn the_extensions_are_set_up_before_the_mint_in_one_batch() {
    let code = mint_code("pausable = payer, close_authority = None", "");
    assert_in_order(
        &code,
        &[
            "extensions::token_2022_address(&__token_program)",
            "const{naclac_lang::token_constraints::extensions::extended_len(",
            "minimum_balance(__space)",
            "extensions::initialize(__token_program,",
            "InitializeMintCloseAuthorityStep{mint:&__mint,close_authority:",
            "__ext_close_authority.as_ref()",
            "InitializePausableConfigStep{mint:&__mint,authority:&__ext_pausable}",
            "InitializeMintStep{mint:&__mint,decimals:__decimals,mint_authority:&__authority,",
        ],
    );
    for absent in ["Pointer", "Metadata", "__init_args"] {
        assert!(!code.contains(absent), "{code}");
    }
}

#[test]
fn a_mint_with_extensions_may_have_no_freeze_authority() {
    for (value, source) in [
        (
            "None",
            "&::core::option::Option::<naclac_lang::prelude::Address>::None",
        ),
        ("payer", "&payer"),
    ] {
        let code = mint_code(&format!("freeze_authority = {value}, pausable = payer"), "");
        let binding = format!(
            "let__freeze_authority:::core::option::Option<{PRELUDE}Address>=\
             {PRELUDE}ConstraintValue::into_value({source});"
        );
        assert_in_order(
            &code,
            &[&binding, "freeze_authority:__freeze_authority.as_ref()"],
        );
    }
}

#[test]
fn metadata_brings_its_pointer_and_the_rent_of_its_text() {
    let code = mint_code(&metadata("payer"), "");
    assert_in_order(
        &code,
        &[
            "extensions::metadata_entry_len(&__text)",
            "InitializeMetadataPointerStep{mint:&__mint,",
            "metadata_address:::core::option::Option::Some(&__mint_address)",
            "authority:::core::option::Option::None",
            "InitializeMintStep{",
            "InitializeTokenMetadataStep{metadata:&__mint,update_authority:&__update_authority,",
        ],
    );
    assert_eq!(code.matches("initialize(").count(), 1, "{code}");
    assert!(!code.contains("UpdateTokenMetadataAuthorityStep"), "{code}");
    assert!(!code.contains("minimum_balance(__space)"), "{code}");
}

#[test]
fn a_written_pointer_replaces_the_automatic_one() {
    let pointer = "metadata_pointer(metadata_address = payer, authority = None)";
    let code = mint_code(&format!("{pointer}, {}", metadata("payer")), "");
    let steps = code.matches("InitializeMetadataPointerStep{").count();
    assert_eq!(steps, 1, "{code}");
    assert!(!code.contains("__mint_address"), "{code}");
}

#[test]
fn metadata_without_an_update_authority_is_given_up_after_it_is_written() {
    let code = mint_code(&metadata("None"), "");
    assert_in_order(
        &code,
        &[
            "InitializeTokenMetadataStep{metadata:&__mint,update_authority:&__mint_authority,",
            "UpdateTokenMetadataAuthorityStep{metadata:&__mint,",
            "new_authority:::core::option::Option::None",
        ],
    );
}

#[test]
fn a_mint_authority_that_is_a_pda_signs_with_its_seeds() {
    let code = init_code(&format!(
        "#[account(init, payer = payer, mint(decimals = 6, authority = vault, {}))]
         mint: Account<Mint>,
         #[account(mut)] payer: Signer,
         #[account(seeds = [b\"v\"], bump)] vault: Account<Vault>,
         token_program: Interface<TokenInterface>,
         system_program: Program<System>",
        metadata("payer")
    ));
    assert_in_order(
        &code,
        &[
            "let__authority_bump_arr_vault=[__bump_vault];",
            "&[__authority_seed_set_vault.signer()]",
        ],
    );
    let wallet = mint_code(&metadata("payer"), "");
    assert!(!wallet.contains("__authority_seed_set"), "{wallet}");
}

#[test]
fn a_mint_that_is_its_own_authority_signs_once() {
    let code = init_code(
        "#[account(init, payer = payer, seeds = [b\"m\"], bump, mint(decimals = 6,
         authority = mint, group(max_size = 5, update_authority = None)))]
         mint: Account<Mint>,
         #[account(mut)] payer: Signer,
         token_program: Program<Token2022>,
         system_program: Program<System>",
    );
    let signers = format!("&[{PRELUDE}CpiSigner]=&[__signer_seed_set.signer()]");
    assert!(code.contains(&signers), "{code}");
}

const GROUP_FIELDS: &str = "#[account(mut)] group: InterfaceAccount<Mint>, leader: Signer,";

#[test]
fn a_group_and_a_member_follow_the_mint() {
    let code = mint_code("group(max_size = 5, update_authority = payer)", "");
    assert_in_order(
        &code,
        &[
            "InitializeGroupPointerStep{",
            "InitializeMintStep{",
            "InitializeTokenGroupStep{group:&__mint,",
        ],
    );
    let member = "group_member(group = group, group_update_authority = leader)";
    let code = mint_code(member, GROUP_FIELDS);
    assert_in_order(
        &code,
        &[
            "to_cpi_handle_mut(&mutgroup)",
            "InitializeGroupMemberPointerStep{",
            "InitializeMintStep{",
            "InitializeTokenGroupMemberStep{member:&__mint,",
        ],
    );
}

#[test]
fn a_member_writes_to_its_group() {
    let member = "group_member(group = group, group_update_authority = leader)";
    for group in [
        "group: InterfaceAccount<Mint>, leader: Signer,",
        "#[account(mut)] other: InterfaceAccount<Mint>, leader: Signer,",
    ] {
        let code = mint_code(member, group);
        assert_rejected(&code, "must name another field that is `mut`");
    }
}

#[test]
fn what_follows_the_mint_needs_a_signing_authority() {
    let code = init_code(&format!(
        "#[account(init, payer = payer, mint(decimals = 6, authority = owner, {}))]
         mint: Account<Mint>,
         #[account(mut)] payer: Signer,
         owner: SystemAccount,
         token_program: Program<Token2022>,
         system_program: Program<System>",
        metadata("payer")
    ));
    assert_rejected(&code, "`authority` signs when `metadata` is written");
    let member = "group_member(group = group, group_update_authority = leader)";
    let fields = GROUP_FIELDS.replace("leader: Signer", "leader: SystemAccount");
    let code = mint_code(member, &fields);
    assert_rejected(&code, "`group_update_authority` signs when `group_member`");
}

#[test]
fn the_update_authority_of_metadata_is_an_account() {
    let code = mint_code(&metadata("args.authority"), "");
    assert_rejected(&code, "`update_authority` of `metadata` must name a field");
}

#[test]
fn the_classic_token_program_has_no_extensions() {
    let fields = "#[account(init, payer = payer, KEYS)] made: Account<Made>,
         mint: Account<Mint>,
         #[account(mut)] payer: Signer,
         token_program: Program<Token>,
         system_program: Program<System>";
    for keys in [
        "mint(decimals = 6, authority = payer, non_transferable)",
        "token(mint = mint, authority = payer, immutable_owner)",
    ] {
        let code = init_code(&fields.replace("KEYS", keys));
        assert_rejected(&code, "extensions need Token-2022");
    }
}

#[test]
fn an_immutable_owner_is_set_before_the_token_account() {
    let code = init_code(
        "#[account(init, payer = payer, token(mint = mint, authority = payer, immutable_owner))]
         vault: Account<TokenAccount>,
         mint: Account<Mint>,
         #[account(mut)] payer: Signer,
         token_program: Program<Token2022>,
         system_program: Program<System>",
    );
    assert_in_order(
        &code,
        &[
            "extensions::immutable_owner_space(&__mint)",
            "InitializeImmutableOwnerStep{account:&__account}",
            "InitializeAccountStep{account:&__account,mint:&__mint,owner:&__authority",
        ],
    );
}

#[test]
fn a_mint_that_only_limits_existing_extensions_is_created_plain() {
    let code = init_code(
        "#[account(init_if_needed, payer = payer, mint(decimals = 6, authority = payer,
         allowed_extensions = ALLOWED))]
         mint: Account<Mint>,
         #[account(mut)] payer: Signer,
         token_program: Program<Token>,
         system_program: Program<System>",
    );
    assert!(code.contains("AccountConstraintInit"), "{code}");
    assert!(!code.contains("extensions::"), "{code}");
}

#[test]
fn the_steps_are_named_in_the_prelude() {
    let code = mint_code("non_transferable", "");
    let step = format!("{PRELUDE}InitializeNonTransferableMintStep{{mint:&__mint,}}");
    assert!(code.contains(&step), "{code}");
}
