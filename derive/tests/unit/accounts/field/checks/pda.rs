//! Unit tests for `src/accounts/field/checks/pda.rs`.

use {
    super::{const_pda, pda_checks, peeled_seed_root, PdaChecks, PdaSeeds},
    crate::accounts::field::parser::parse_struct_fields,
};

const RUNTIME_NAMES: [&str; 8] = [
    "a",
    "user",
    "owner",
    "id",
    "args",
    "payer",
    "other",
    "program_id",
];

fn runtime_names() -> Vec<String> {
    RUNTIME_NAMES.iter().map(ToString::to_string).collect()
}

fn expr(source: &str) -> syn::Expr {
    syn::parse_str(source).unwrap()
}

#[test]
fn a_seed_root_is_found_under_references_and_byte_views() {
    for (seed, root) in [
        ("SEED", "SEED"),
        ("&SEED", "SEED"),
        ("SEED.as_ref()", "SEED"),
        ("&SEED.as_ref()", "SEED"),
        ("\"vault\".as_bytes()", "\"vault\""),
        ("&5u64.to_le_bytes()", "5u64 . to_le_bytes ()"),
        ("&[1u8]", "[1u8]"),
        ("SEED.as_ref(1)", "SEED . as_ref (1)"),
    ] {
        let parsed = expr(seed);
        let found = peeled_seed_root(&parsed);
        assert_eq!(quote::quote!(#found).to_string(), root, "{seed}");
    }
}

fn field(source: &str) -> crate::accounts::field::parser::ParsedField {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {source} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    parse_struct_fields(named).unwrap().remove(0)
}

fn is_const(source: &str) -> bool {
    let field = field(source);
    let seeds = field.pda_seed.clone().unwrap();
    const_pda(&field, &seeds, &runtime_names()).is_some()
}

#[test]
fn a_pda_is_const_only_when_no_part_names_a_runtime_value() {
    assert!(is_const(
        "#[account(seeds = [SEED_A, b\"x\"], bump)] a: Account<A>"
    ));
    assert!(is_const(
        "#[account(seeds = [SEED_A, &1u64.to_le_bytes(), &[7u8], 9u8], bump)] a: Account<A>"
    ));
    assert!(is_const(
        "#[account(seeds = [SEED_A], bump, seeds::program = OTHER_PROGRAM)] a: Account<A>"
    ));
    assert!(is_const(
        "#[account(seeds = [SEED_A], bump, seeds::program = crate::other_program())] \
         a: Account<A>"
    ));

    assert!(!is_const(
        "#[account(seeds = [SEED_A, user.address().as_ref()], bump)] a: Account<A>"
    ));
    assert!(!is_const(
        "#[account(seeds = [SEED_A, &id.to_le_bytes()], bump)] a: Account<A>"
    ));
    assert!(!is_const(
        "#[account(seeds = [SEED_A, &args.id.to_le_bytes()], bump)] a: Account<A>"
    ));
    assert!(!is_const(
        "#[account(seeds = [SEED_A], bump, seeds::program = other.address())] a: Account<A>"
    ));
    assert!(!is_const(
        "#[account(seeds = [SEED_A, program_id.as_ref()], bump)] a: Account<A>"
    ));
}

#[test]
fn a_typed_seeds_call_is_const_only_when_no_argument_names_a_runtime_value() {
    let no_arguments = field("#[account(seeds = Config::seeds(), bump)] a: Account<A>");
    let seeds = no_arguments.pda_seed.clone().unwrap();
    let initializer = const_pda(&no_arguments, &seeds, &runtime_names())
        .expect("no arguments")
        .to_string();
    assert!(
        initializer.contains("Config :: __naclac_const_pda (& crate :: ID)"),
        "{initializer}"
    );

    assert!(is_const(
        "#[account(seeds = Vault::seeds(ADMIN, 1), bump)] a: Account<A>"
    ));
    assert!(!is_const(
        "#[account(seeds = Vault::seeds(ADMIN, id), bump)] a: Account<A>"
    ));
    assert!(!is_const(
        "#[account(seeds = Vault::seeds(owner.address(), 1), bump)] a: Account<A>"
    ));
}

fn rendered(field: &crate::accounts::field::parser::ParsedField) -> String {
    match pda_checks(field, &runtime_names()) {
        Some(PdaChecks::Metadata(tokens) | PdaChecks::Constraint(tokens)) => tokens.to_string(),
        None => String::new(),
    }
}

#[test]
fn typed_seeds_on_an_account_field_must_be_the_accounts_own_or_a_seeds_type() {
    let code = rendered(&field(
        "#[account(seeds = Config::seeds(), bump)] a: Account<A>",
    ));
    assert!(
        code.contains("< Config as naclac_lang :: prelude :: SeedsFor < A >> :: VALID"),
        "{code}"
    );
    let interface = rendered(&field(
        "#[account(seeds = crate::pool::Pool::seeds(), bump)] a: InterfaceAccount<Mint>",
    ));
    assert!(
        interface.contains(
            "< crate :: pool :: Pool as naclac_lang :: prelude :: SeedsFor < Mint >> :: VALID"
        ),
        "{interface}"
    );
    let boxed = rendered(&field(
        "#[account(seeds = Config::seeds(), bump)] a: Box<Account<A>>",
    ));
    assert!(boxed.contains("SeedsFor < A >"), "{boxed}");
}

#[test]
fn typed_seeds_on_a_field_that_is_not_an_account_wrapper_and_list_seeds_are_not_checked() {
    let mint = rendered(&field(
        "#[account(seeds = VaultSeeds::seeds(), bump)] a: Mint",
    ));
    assert!(!mint.contains("SeedsFor"), "{mint}");
    let list = rendered(&field("#[account(seeds = [b\"x\"], bump)] a: Account<A>"));
    assert!(!list.contains("SeedsFor"), "{list}");
}

#[test]
fn a_constant_typed_seeds_call_is_precomputed_and_not_derived_at_runtime() {
    let code = rendered(&field(
        "#[account(seeds = Config::seeds(), bump)] a: Account<A>",
    ));
    assert!(code.contains("const __NACLAC_PDA_0"), "{code}");
    assert!(!code.contains("matches_program_address"), "{code}");
    assert!(!code.contains("as_slices"), "{code}");
}

#[test]
fn a_typed_seeds_call_is_derived_at_runtime_from_the_types_own_seed_set() {
    let typed = field("#[account(seeds = Vault::seeds(owner.address(), id), bump)] a: Account<A>");
    let seeds = typed.pda_seed.clone().unwrap();
    assert!(matches!(seeds, PdaSeeds::Typed(_)));
    assert!(const_pda(&typed, &seeds, &runtime_names()).is_none());
    let code = rendered(&typed);
    assert!(code.contains("Vault :: seeds"), "{code}");
    assert!(
        code.contains("ToAddress :: address (& (owner . address ()))"),
        "{code}"
    );
    assert!(code.contains("as_slices ()"), "{code}");
}

#[test]
fn a_typed_seeds_value_must_be_a_list_or_a_seeds_call() {
    let item: syn::ItemStruct =
        syn::parse_str("struct S { #[account(seeds = some_value, bump)] a: Account<A> }").unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let message = parse_struct_fields(named)
        .unwrap()
        .remove(0)
        .parse_error
        .expect("rejected")
        .to_string();
    assert!(message.contains("takes a list"), "{message}");
}

#[test]
fn every_creation_takes_a_bare_bump_for_every_kind_of_seed() {
    for seeds in ["SEED_A", "SEED_A, user.address().as_ref()"] {
        for creation in ["init", "init_if_needed", "init_unchecked"] {
            let explicit = field(&format!(
                "#[account({creation}, payer = payer, seeds = [{seeds}], bump = args.bump)] \
                 a: Account<A>"
            ));
            assert!(
                rendered(&explicit).contains("takes a bare"),
                "{creation} with {seeds}"
            );
            let bare = field(&format!(
                "#[account({creation}, payer = payer, seeds = [{seeds}], bump)] a: Account<A>"
            ));
            assert!(
                !rendered(&bare).contains("compile_error"),
                "{creation} with {seeds}"
            );
        }
    }
}

#[test]
fn an_existing_account_may_still_check_an_explicit_bump() {
    let existing = field(
        "#[account(seeds = [SEED_A, user.address().as_ref()], bump = args.bump)] \
         a: Account<A>",
    );
    assert!(!rendered(&existing).contains("compile_error"));
}

#[test]
fn an_explicit_bump_on_constant_seeds_is_an_error_for_every_type() {
    for ty in ["Account<A>", "UncheckedAccount"] {
        let code = rendered(&field(&format!(
            "/// SAFETY: test. \n #[account(seeds = [SEED_A], bump = 3)] a: {ty}"
        )));
        assert_eq!(code.matches("compile_error").count(), 1, "{code}");
        assert!(code.contains("found at compile time"), "{code}");
        assert!(code.contains("let expected_bump = 0u8"), "{code}");
        assert!(!code.contains("expected_pda"), "{code}");
    }
}

#[test]
fn a_bare_bump_on_constant_seeds_is_precomputed_for_every_type() {
    for ty in ["Account<A>", "UncheckedAccount"] {
        let code = rendered(&field(&format!(
            "/// SAFETY: test. \n #[account(seeds = [SEED_A], bump)] a: {ty}"
        )));
        assert!(!code.contains("compile_error"), "{code}");
        assert!(code.contains("const __NACLAC_PDA_0"), "{code}");
    }
}

#[test]
fn an_explicit_bump_is_one_hash_and_a_compare_for_every_type() {
    for ty in ["Account<A>", "UncheckedAccount"] {
        let code = rendered(&field(&format!(
            "/// SAFETY: test. \n #[account(seeds = [SEED_A, user.address().as_ref()], bump = args.bump)] a: {ty}"
        )));
        assert!(!code.contains("compile_error"), "{code}");
        assert!(code.contains("matches_program_address"), "{code}");
        assert!(!code.contains("verify_canonical_address"), "{code}");
        assert!(!code.contains("OWNER_VALIDATED"), "{code}");
    }
}

#[test]
fn a_bare_bump_on_an_existing_account_checks_its_stored_bump_or_searches_once() {
    let code = rendered(&field(
        "#[account(seeds = [SEED_A, user.address().as_ref()], bump)] a: Account<A>",
    ));
    assert!(code.contains("stored_bump"), "{code}");
    assert!(code.contains("matches_program_address"), "{code}");
    assert!(code.contains("find_bump_for_address"), "{code}");
    assert!(!code.contains("expected_pda"), "{code}");
}

#[test]
fn a_bare_bump_on_an_unchecked_account_runs_the_canonical_search() {
    let code = rendered(&field(
        "/// SAFETY: test. \n #[account(seeds = [SEED_A, user.address().as_ref()], bump)] \
         a: UncheckedAccount",
    ));
    assert!(!code.contains("compile_error"), "{code}");
    assert!(code.contains("verify_canonical_address"), "{code}");
    assert!(!code.contains("matches_program_address"), "{code}");
}

#[test]
fn a_pda_field_error_leaves_no_undefined_locals() {
    let init = rendered(&field(
        "#[account(init, payer = payer, seeds = [SEED_A, user.address().as_ref()])] \
         a: Account<A>",
    ));
    let existing = rendered(&field(
        "/// SAFETY: test. \n #[account(seeds = [SEED_A, user.address().as_ref()])] \
         a: UncheckedAccount",
    ));
    for code in [init, existing] {
        assert_eq!(code.matches("compile_error").count(), 1, "{code}");
        assert!(code.contains("let expected_bump = 0u8"), "{code}");
        assert!(!code.contains("expected_pda"), "{code}");
    }
}

#[test]
fn a_bare_bump_init_verifies_the_address_in_place() {
    let code = rendered(&field(
        "#[account(init, payer = payer, seeds = [SEED_A, user.address().as_ref()], bump)] \
         a: Account<A>",
    ));
    assert!(code.contains("verify_canonical_address"), "{code}");
    assert!(!code.contains("find_program_address"), "{code}");
    assert!(!code.contains("expected_pda"), "{code}");
}

#[test]
fn typed_seeds_on_a_migration_must_be_those_of_its_old_type() {
    let code = rendered(&field(
        "#[account(mut, seeds = Old::seeds(user.address()), bump, realloc::payer = payer)] \
         a: Migration<Old, New>",
    ));
    assert!(
        code.contains("< Old as naclac_lang :: prelude :: SeedsFor < Old >> :: VALID"),
        "{code}"
    );
}

#[test]
fn a_bare_bump_on_a_system_account_takes_the_canonical_search() {
    let code = rendered(&field(
        "#[account(seeds = [SEED_A, user.address().as_ref()], bump)] a: SystemAccount",
    ));
    assert!(code.contains("verify_canonical_address"), "{code}");
    assert!(!code.contains("find_bump_for_address"), "{code}");
}
