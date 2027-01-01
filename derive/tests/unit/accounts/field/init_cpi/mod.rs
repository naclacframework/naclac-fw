//! Unit tests for `src/accounts/field/init_cpi/mod.rs`.

use {
    super::generate_init_cpi,
    crate::accounts::field::parser::{parse_struct_fields, ParsedField},
};

const INTO_VALUE: &str = "naclac_lang::prelude::ConstraintValue::into_value";

const MINT_INIT: &str = concat!(
    "<naclac_lang::token_constraints::mint::Constraintas",
    "naclac_lang::prelude::AccountConstraintInit<Account<Mint>>>"
);

const TOKEN_INIT: &str = concat!(
    "<naclac_lang::token_constraints::token::Constraintas",
    "naclac_lang::prelude::AccountConstraintInit<Account<TokenAccount>>>"
);

const MINT_FIELDS: &str = "
    mint: Account<Mint>,
    owner: Signer,
    #[account(mut)] payer: Signer,
    token_program: Program<Token>,
    system_program: Program<System>";

fn parse(fields: &str) -> Vec<ParsedField> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    parse_struct_fields(named).unwrap()
}

fn init_code(fields: &str) -> String {
    let parsed = parse(fields);
    generate_init_cpi(&parsed[0], &parsed)
        .to_string()
        .replace(' ', "")
}

fn mint_init_code(kind: &str) -> String {
    let attribute = "payer = payer, mint::decimals = 6, mint::authority = owner";
    init_code(&format!("#[account({kind}, {attribute})] {MINT_FIELDS}"))
}

#[test]
fn a_mint_is_created_through_the_mint_constraint() {
    let generated = mint_init_code("init");
    let owner = format!("{MINT_INIT}::owner(&__init_args)");
    let space = format!("{MINT_INIT}::space(&__init_args)");
    let initialize = format!("{MINT_INIT}::initialize(info,0usize,");
    let decimals = format!(".decimals({INTO_VALUE}(&(6)))");
    let program = format!(".token_program({INTO_VALUE}(&(accounts[3usize])))");

    for expected in [owner, space, initialize, decimals, program] {
        assert!(generated.contains(&expected), "{generated}");
    }
    for removed in ["initialize_mint_signed", "TOKEN_PROGRAM_ID"] {
        assert!(!generated.contains(removed), "{generated}");
    }
}

#[test]
fn a_token_account_is_created_through_the_token_constraint() {
    let generated = init_code(
        "#[account(init, payer = payer, token::mint = mint, token::authority = owner)]
         vault: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer,
         #[account(mut)] payer: Signer,
         token_program: Program<Token>,
         system_program: Program<System>",
    );
    let initialize = format!("{TOKEN_INIT}::initialize(");
    let mint = format!(".mint({INTO_VALUE}(&accounts[1usize]))");
    let authority = format!(".authority({INTO_VALUE}(&owner))");

    for expected in [initialize, mint, authority] {
        assert!(generated.contains(&expected), "{generated}");
    }
    let removed = "initialize_account_signed";
    assert!(!generated.contains(removed), "{generated}");
}

#[test]
fn an_associated_token_account_is_created_through_its_constraint() {
    let generated = init_code(
        "#[account(init_if_needed, payer = payer, associated_token::mint = mint, associated_token::authority = owner)]
         ata: Account<TokenAccount>,
         mint: Account<Mint>,
         owner: Signer,
         #[account(mut)] payer: Signer,
         token_program: Program<Token>,
         associated_token_program: Program<AssociatedToken>,
         system_program: Program<System>",
    );
    let create = concat!(
        "<naclac_lang::token_constraints::associated_token::Constraintas",
        "naclac_lang::prelude::AccountConstraintCreate<Account<TokenAccount>>>::create("
    );
    let program = format!(".associated_token_program({INTO_VALUE}(&(accounts[5usize])))");
    let expected = [
        create.to_string(),
        program,
        "idempotent:true".to_string(),
        "extra_accounts:::core::option::Option::None".to_string(),
    ];

    for expected in expected {
        assert!(generated.contains(&expected), "{generated}");
    }
    for removed in ["AccountAlreadyInitialized", "create_idempotent"] {
        assert!(!generated.contains(removed), "{generated}");
    }
}

#[test]
fn space_is_refused_on_an_account_a_namespace_creates() {
    for keys in [
        "mint::decimals = 6, mint::authority = owner",
        "token::mint = mint, token::authority = owner",
        "associated_token::mint = mint, associated_token::authority = owner",
    ] {
        let generated = init_code(&format!(
            "#[account(init, payer = payer, space = 200, {keys})] made: Account<Made>,
             mint: Account<Mint>,
             owner: Signer,
             #[account(mut)] payer: Signer,
             token_program: Program<Token>,
             associated_token_program: Program<AssociatedToken>,
             system_program: Program<System>"
        ));
        assert!(generated.contains("compile_error!"), "{generated}");
        assert!(
            generated.contains("`space`on`made`isneverread"),
            "{generated}"
        );
    }
}

#[test]
fn an_init_field_must_be_empty_and_an_init_if_needed_field_need_not() {
    let created = mint_init_code("init");
    let maybe_created = mint_init_code("init_if_needed");
    assert!(created.contains("AccountAlreadyInitialized"), "{created}");
    assert!(!maybe_created.contains("AccountAlreadyInitialized"));
}

#[test]
fn an_init_unchecked_mint_is_initialized_after_the_plain_create_call() {
    let generated = mint_init_code("init_unchecked");
    let create = generated.find("create_account_signed_unchecked(");
    let initialize = generated.find(&format!("{MINT_INIT}::initialize(info,"));
    assert!(create.is_some() && create < initialize, "{generated}");
    assert!(
        generated.contains("AccountAlreadyInitialized"),
        "{generated}"
    );
    assert!(!generated.contains("create_account_signed("), "{generated}");
}

fn plain_init_code(kind: &str) -> String {
    init_code(&format!(
        "#[account({kind}, payer = payer)] counter: Account<Counter>,
         #[account(mut)] payer: Signer,
         system_program: Program<System>"
    ))
}

#[test]
fn an_init_field_checks_the_owner_of_an_adopted_account_on_each_runtime() {
    let generated = plain_init_code("init");
    assert_eq!(
        generated.matches("ConstraintOwner").count(),
        2,
        "{generated}"
    );
}

#[test]
fn an_init_if_needed_field_also_checks_the_owner_of_an_existing_account() {
    let generated = plain_init_code("init_if_needed");
    assert_eq!(
        generated.matches("ConstraintOwner").count(),
        3,
        "{generated}"
    );
}

#[test]
fn an_init_if_needed_field_with_a_relation_records_that_it_created_the_account() {
    let generated = init_code(
        "#[account(init_if_needed, payer = payer, authority = payer)] counter: Account<Counter>,
         #[account(mut)] payer: Signer,
         system_program: Program<System>",
    );
    assert!(generated.contains("__created_counter=true;"), "{generated}");
    let without_relation = plain_init_code("init_if_needed");
    assert!(
        !without_relation.contains("__created"),
        "{without_relation}"
    );
}

#[test]
fn a_pda_payer_signs_the_create_call_with_its_own_seeds() {
    let generated = init_code(
        "#[account(init, payer = vault, seeds = [b\"c\"], bump)] counter: Account<Counter>,
         /// SAFETY: a lamports-only PDA owned by the system program.
         #[account(mut, seeds = [b\"v\"], bump)] vault: UncheckedAccount,
         system_program: Program<System>",
    );
    assert!(
        generated.contains("__payer_seed_set.signer(),"),
        "{generated}"
    );
    assert_eq!(
        generated.matches("create_signer_seeds,").count(),
        2,
        "{generated}"
    );
    let wallet_payer = plain_init_code("init");
    assert!(!wallet_payer.contains("__payer_seed_set"), "{wallet_payer}");
}

#[test]
fn a_namespace_created_account_leaves_the_owner_to_its_own_type() {
    let generated = mint_init_code("init_if_needed");
    assert!(!generated.contains("ConstraintOwner"), "{generated}");
}
