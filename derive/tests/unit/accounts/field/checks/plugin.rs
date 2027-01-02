//! Unit tests for `src/accounts/field/checks/plugin.rs`.

use {
    super::generate_plugin_checks,
    crate::accounts::field::{
        checks::generate_security_checks,
        parser::{parse_struct_fields, ParsedField},
    },
};

/// Every field must parse: a rejected one loses its constraints, so a test asserting that
/// something is not generated would pass without testing it.
fn parse(fields: &str) -> Vec<ParsedField> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let parsed = parse_struct_fields(named).unwrap();
    for field in &parsed {
        assert!(field.parse_error.is_none(), "rejected: {fields}");
    }
    parsed
}

fn code(fields: &str) -> String {
    let parsed = parse(fields);
    generate_plugin_checks(&parsed[0], &parsed)
        .to_string()
        .replace(' ', "")
}

fn constraint_code(fields: &str) -> String {
    let parsed = parse(fields);
    let names = crate::accounts::field::checks::runtime_names(&parsed, &[]);
    generate_security_checks(&parsed[0], &parsed, &names)
        .1
        .to_string()
        .replace(' ', "")
}

const INTO_VALUE: &str = "naclac_lang::prelude::ConstraintValue::into_value";

/// Whether `generated` sets `key` from the value read through `source`.
fn sets(generated: &str, key: &str, source: &str) -> bool {
    generated.contains(&format!(".{key}({INTO_VALUE}({source}))"))
}

#[test]
fn a_field_without_plugin_keys_generates_nothing() {
    assert_eq!(code("#[account(mut)] v: Account<Vault>"), "");
}

#[test]
fn keys_of_one_namespace_become_one_rules_check_and_one_call() {
    let generated = code(
        "#[account(my_vault::fee_bps = 30, my_vault::admin = admin)] v: Account<Vault>,
         admin: Signer",
    );
    let call = concat!(
        "<my_vault::Constraintasnaclac_lang::prelude::",
        "AccountConstraint<_>>::check(&v,"
    );
    let build = "&<my_vault::Argsas::core::default::Default>::default()";

    assert_eq!(generated.matches("my_vault::RULES.check").count(), 1);
    assert!(generated.contains(r#"&["fee_bps","admin"]"#), "{generated}");
    assert!(generated.contains("ConstraintPhase::Check"), "{generated}");
    assert_eq!(generated.matches(call).count(), 1, "{generated}");
    assert_eq!(generated.matches(build).count(), 1, "{generated}");
    assert!(sets(&generated, "fee_bps", "&(30)"), "{generated}");
    assert!(sets(&generated, "admin", "&admin"), "{generated}");
    assert!(!generated.contains("..::core"), "{generated}");
    assert!(
        generated.contains(".map_err(|e|e.err(0usize))?"),
        "{generated}"
    );
}

#[test]
fn values_are_bound_in_the_order_written() {
    let generated = code("#[account(my_vault::b = 2, my_vault::a = 1)] v: Account<Vault>");
    let first = generated.find(".b(").unwrap();
    let second = generated.find(".a(").unwrap();
    assert!(first < second, "{generated}");
    assert!(sets(&generated, "b", "&(2)"), "{generated}");
    assert!(sets(&generated, "a", "&(1)"), "{generated}");
}

#[test]
fn a_value_naming_an_account_field_reads_its_raw_slot() {
    let generated = code(
        "#[account(my_vault::pool = pool)] v: Account<Vault>,
         pool: Account<Pool>",
    );
    assert!(sets(&generated, "pool", "&accounts[1usize]"), "{generated}");
}

#[test]
fn different_namespaces_are_checked_separately() {
    let generated = code("#[account(a::x = 1, b::y = 2)] v: Account<Vault>");
    assert_eq!(generated.matches("::RULES.check").count(), 2);
    assert!(generated.contains("a::RULES.check"), "{generated}");
    assert!(generated.contains("b::RULES.check"), "{generated}");
}

#[test]
fn a_field_being_created_is_checked_in_the_init_phase() {
    let generated = code(
        "#[account(init, payer = payer, my_vault::fee_bps = 1)] v: Account<Vault>,
         #[account(mut)] payer: Signer",
    );
    assert!(generated.contains("ConstraintPhase::Init"), "{generated}");
}

#[test]
fn token_keys_on_an_existing_account_call_the_token_constraint() {
    let generated = constraint_code(
        "#[account(token::mint = mint, token::authority = owner)] vault: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer",
    );
    let call = concat!(
        "<naclac_lang::token_constraints::token::Constraintas",
        "naclac_lang::prelude::AccountConstraint<_>>::check(&vault,"
    );
    assert_eq!(generated.matches(call).count(), 1, "{generated}");
    assert!(sets(&generated, "mint", "&accounts[1usize]"), "{generated}");
    assert!(sets(&generated, "authority", "&owner"), "{generated}");
    assert!(!generated.contains("check_mint"), "{generated}");
    assert!(!generated.contains("check_authority"), "{generated}");
}

#[test]
fn a_key_with_an_error_of_its_own_returns_it() {
    let error = "naclac_lang::prelude::NaclacError::";
    let other = "e=>e.err(0usize),";
    let generated = constraint_code(
        "#[account(token(mint = mint @ E::Mint, authority = owner), \
         token::token_program = program @ E::Program)]
         vault: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer,
         program: Program<Token>",
    );
    for arm in [
        format!("{error}ConstraintTokenMint=>E::Mint.into(),"),
        format!("{error}ProgramIdMismatch=>E::Program.into(),"),
        other.to_string(),
    ] {
        assert!(generated.contains(&arm), "{arm}\n{generated}");
    }
    assert!(
        !generated.contains("ConstraintTokenAuthority"),
        "{generated}"
    );

    let generated = constraint_code(
        "#[account(associated_token(mint = mint, authority = owner @ E::Owner, \
         token_program = program @ E::Program))]
         vault: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer,
         program: Program<Token>",
    );
    for arm in [
        format!("{error}ConstraintTokenAuthority=>E::Owner.into(),"),
        format!("{error}ConstraintOwner=>E::Program.into(),"),
        format!("{error}ProgramIdMismatch=>E::Program.into(),"),
    ] {
        assert!(generated.contains(&arm), "{arm}\n{generated}");
    }
}

#[test]
fn a_written_none_is_given_its_type() {
    let none = "&::core::option::Option::<naclac_lang::prelude::Address>::None";
    let generated = constraint_code(
        "#[account(token(mint = mint, delegate = None, close_authority = owner))]
         vault: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer",
    );
    assert!(sets(&generated, "delegate", none), "{generated}");
    assert!(sets(&generated, "close_authority", "&owner"), "{generated}");

    let generated = constraint_code(
        "#[account(mint(authority = None, freeze_authority = None))] mint: Account<Mint>",
    );
    assert!(sets(&generated, "authority", none), "{generated}");
    assert!(sets(&generated, "freeze_authority", none), "{generated}");
}

#[test]
fn mint_keys_on_an_existing_mint_call_the_mint_constraint() {
    let generated = constraint_code(
        "#[account(mint::decimals = 6, mint::authority = owner, mint::freeze_authority = owner)]
         mint: Account<Mint>,
         owner: Signer",
    );
    let call = concat!(
        "<naclac_lang::token_constraints::mint::Constraintas",
        "naclac_lang::prelude::AccountConstraint<_>>::check(&mint,"
    );
    assert_eq!(generated.matches(call).count(), 1, "{generated}");
    assert!(sets(&generated, "decimals", "&(6)"), "{generated}");
    assert!(sets(&generated, "authority", "&owner"), "{generated}");
    assert!(
        sets(&generated, "freeze_authority", "&owner"),
        "{generated}"
    );
    assert!(!generated.contains("check_decimals"), "{generated}");
}

#[test]
fn associated_token_keys_on_an_existing_account_call_its_constraint() {
    let generated = constraint_code(
        "#[account(associated_token::mint = mint, associated_token::authority = owner, associated_token::bump = 7)]
         ata: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer,
         token_program: Program<Token>",
    );
    let call = concat!(
        "<naclac_lang::token_constraints::associated_token::Constraintas",
        "naclac_lang::prelude::AccountConstraint<_>>::check(&ata,"
    );
    let removed = "find_associated_token_bump";

    assert_eq!(generated.matches(call).count(), 1, "{generated}");
    assert!(sets(&generated, "mint", "&accounts[1usize]"), "{generated}");
    assert!(sets(&generated, "authority", "&owner"), "{generated}");
    assert!(sets(&generated, "bump", "&(7)"), "{generated}");
    assert!(
        sets(&generated, "token_program", "&(accounts[3usize])"),
        "{generated}"
    );
    assert!(!generated.contains(removed), "{generated}");
}

#[test]
fn a_written_token_program_alone_triggers_the_check_on_an_existing_account() {
    for (namespace, ty) in [
        ("mint", "InterfaceAccount<Mint>"),
        ("token", "InterfaceAccount<TokenAccount>"),
    ] {
        let generated = constraint_code(&format!(
            "#[account({namespace}::token_program = program)] account: {ty},
             program: Interface<TokenInterface>"
        ));
        let call = format!("token_constraints::{namespace}::Constraintas");
        assert_eq!(generated.matches(&call).count(), 1, "{generated}");
        assert!(
            sets(&generated, "token_program", "&(accounts[1usize])"),
            "{generated}"
        );
    }
}

#[test]
fn a_written_token_program_runs_only_the_check_for_its_kind_of_account() {
    for (written, runs, skipped) in [
        ("token", "token", "mint"),
        ("mint", "mint", "token"),
        ("associated_token", "token", "mint"),
    ] {
        let generated = constraint_code(&format!(
            "/// SAFETY: test input.
             #[account({written}::token_program = program)] account: UncheckedAccount,
             program: Interface<TokenInterface>"
        ));
        let runs = format!("token_constraints::{runs}::Constraintas");
        let skipped = format!("token_constraints::{skipped}::Constraintas");
        assert_eq!(generated.matches(&runs).count(), 1, "{generated}");
        assert!(!generated.contains(&skipped), "{generated}");
    }
}

/// The `associated_token::` check does not itself require a token program to be Token or
/// Token-2022; on an `UncheckedAccount` the `token::` check that runs with it does.
#[test]
fn a_written_associated_token_program_also_runs_the_token_check() {
    let generated = constraint_code(
        "/// SAFETY: test input.
         #[account(associated_token::mint = mint, associated_token::authority = owner,
                   associated_token::token_program = program)]
         ata: UncheckedAccount,
         mint: Account<Mint>,
         owner: Signer,
         /// SAFETY: test input.
         program: UncheckedAccount",
    );
    for namespace in ["token", "associated_token"] {
        let call = format!("token_constraints::{namespace}::Constraintas");
        assert_eq!(generated.matches(&call).count(), 1, "{generated}");
    }
    assert!(
        !generated.contains("token_constraints::mint"),
        "{generated}"
    );
}

#[test]
fn a_written_token_program_is_not_checked_on_a_created_account() {
    let generated = constraint_code(
        "/// SAFETY: test input.
         #[account(init, payer = payer, mint::decimals = 6, mint::authority = payer, mint::token_program = program)]
         mint: UncheckedAccount,
         #[account(mut)] payer: Signer,
         program: Interface<TokenInterface>",
    );
    assert!(!generated.contains("token_constraints"), "{generated}");
}

#[test]
fn one_token_key_is_passed_alone() {
    let generated = constraint_code(
        "#[account(token::authority = owner)] vault: Account<TokenAccount>,
         owner: Signer",
    );
    assert!(sets(&generated, "authority", "&owner"), "{generated}");
    assert!(!generated.contains(".mint("), "{generated}");
}

#[test]
fn token_keys_are_checked_on_init_if_needed_but_not_on_init() {
    let created = constraint_code(
        "#[account(init, payer = payer, token::mint = mint, token::authority = owner)]
         vault: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer,
         #[account(mut)] payer: Signer",
    );
    assert!(!created.contains("token_constraints"), "{created}");

    let maybe_created = constraint_code(
        "#[account(init_if_needed, payer = payer, token::mint = mint, token::authority = owner)]
         vault: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer,
         #[account(mut)] payer: Signer",
    );
    assert!(
        maybe_created.contains("token_constraints::token::Constraint"),
        "{maybe_created}"
    );
}
