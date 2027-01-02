//! Unit tests for `src/accounts/remaining.rs`.

use {
    super::{item_check, split, Shared},
    crate::accounts::{bumps, field::parser::parse_struct_fields},
    quote::format_ident,
};

fn fields_of(source: &str) -> syn::FieldsNamed {
    let item: syn::ItemStruct = syn::parse_str(source).unwrap();
    match item.fields {
        syn::Fields::Named(named) => named,
        _ => panic!("test structs have named fields"),
    }
}

fn error_of(source: &str) -> String {
    match split(&fields_of(source)) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

#[test]
fn a_struct_without_the_field_is_returned_unchanged() {
    let (declared, remaining) = split(&fields_of("struct S { a: Signer, b: Account<X> }")).unwrap();
    assert!(remaining.is_none());
    assert!(declared.named.len() == 2);
}

#[test]
fn the_trailing_field_is_split_off_with_its_item_type() {
    let (declared, remaining) = split(&fields_of(
        "struct S { a: Signer, rest: Remaining<Account<Bet>> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(declared.named.len() == 1);
    assert!(remaining.ident == "rest");
    assert!(!remaining.mutable && remaining.slots.is_none());
    let item = &remaining.item_ty;
    assert!(quote::quote!(#item).to_string() == "Account < Bet >");
}

#[test]
fn mut_and_slots_are_read_from_the_account_attribute() {
    let (_, remaining) = split(&fields_of(
        "struct S { #[account(mut, slots = 10)] rest: Remaining<Account<Bet>> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(remaining.mutable);
    let slots = remaining.slots.unwrap();
    assert!(quote::quote!(#slots).to_string() == "10");
}

#[test]
fn a_safety_doc_comment_is_recorded() {
    let (_, remaining) = split(&fields_of(
        "struct S { /// SAFETY: checked by the handler.\n rest: Remaining<UncheckedAccount> }",
    ))
    .unwrap();
    assert!(remaining.unwrap().has_safety_doc);
}

#[test]
fn the_field_must_be_last() {
    let error = error_of("struct S { rest: Remaining<Account<Bet>>, a: Signer }");
    assert!(error.contains("must be the last field"), "{error}");
}

#[test]
fn a_second_field_is_rejected_because_the_first_is_then_not_last() {
    let error = error_of("struct S { one: Remaining<A>, two: Remaining<B> }");
    assert!(error.contains("must be the last field"), "{error}");
}

#[test]
fn every_supported_key_is_read() {
    let (_, remaining) = split(&fields_of(
        "struct S { #[account(mut, signer, executable, rent_exempt, owner = token_program, \
         slots = 3)] rest: Remaining<A> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(remaining.mutable && remaining.signer && remaining.executable && remaining.rent_exempt);
    let owner = remaining.owner.unwrap();
    assert!(quote::quote!(#owner).to_string() == "token_program");
    assert!(remaining.slots.is_some());
}

#[test]
fn no_key_means_no_check() {
    let (_, remaining) = split(&fields_of("struct S { rest: Remaining<A> }")).unwrap();
    let remaining = remaining.unwrap();
    assert!(!remaining.mutable && !remaining.signer && !remaining.executable);
    assert!(!remaining.rent_exempt && remaining.owner.is_none());
}

#[test]
fn other_account_keys_are_rejected() {
    let error = error_of("struct S { #[account(seeds = [b\"x\"])] rest: Remaining<A> }");
    assert!(error.contains("accepts only `mut`, `signer`"), "{error}");
}

#[test]
fn relations_and_token_and_mint_keys_are_read() {
    let (_, remaining) = split(&fields_of(
        "struct S { #[account(authority = owner @ MyError::Wrong, token::mint = mint, \
         mint::decimals = 6)] rest: Remaining<Account<Bet>> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(remaining.relations.len() == 1);
    let relation = &remaining.relations[0];
    assert!(relation.field == "authority" && relation.custom_error.is_some());
    let keys: Vec<String> = remaining
        .constraints
        .iter()
        .map(|constraint| constraint.key.to_string())
        .collect();
    assert!(keys == ["mint", "decimals"], "{keys:?}");
}

#[test]
fn associated_token_and_plugin_namespaces_are_rejected() {
    for key in ["associated_token::mint = mint", "my_plugin::limit = 3"] {
        let error = error_of(&format!(
            "struct S {{ #[account({key})] rest: Remaining<Account<Bet>> }}"
        ));
        assert!(error.contains("accepts only `mut`, `signer`"), "{error}");
    }
}

#[test]
fn an_unknown_token_key_is_rejected_as_on_a_declared_field() {
    for key in ["token::bump = 1", "token(bump = 1)"] {
        let error = error_of(&format!(
            "struct S {{ #[account({key})] rest: Remaining<A> }}"
        ));
        assert!(error.contains("`bump` is not a key of `token`"), "{error}");
    }
}

#[test]
fn a_key_written_twice_is_rejected() {
    let error = error_of("struct S { #[account(mut, mut)] rest: Remaining<A> }");
    assert!(error.contains("written more than once"), "{error}");
}

#[test]
fn a_relation_on_an_unchecked_list_is_rejected() {
    let error =
        error_of("struct S { #[account(authority = owner)] rest: Remaining<UncheckedAccount> }");
    assert!(error.contains("needs a typed list"), "{error}");
}

fn generated_check(source: &str) -> String {
    let (declared, remaining) = split(&fields_of(source)).unwrap();
    let fields = parse_struct_fields(&declared).unwrap();
    let struct_name = format_ident!("S");
    let generics = syn::Generics::default();
    let bumps = bumps::build(&struct_name, &fields);
    let shared = Shared {
        struct_name: &struct_name,
        generics: &generics,
        fields: &fields,
        remaining: remaining.as_ref(),
        bumps: &bumps,
        relational_checks: Vec::new(),
    };
    item_check(&shared, remaining.as_ref().unwrap()).to_string()
}

#[test]
fn a_list_without_data_constraints_has_no_item_check() {
    let code = generated_check(
        "struct S { owner: Signer, #[account(mut, signer)] rest: Remaining<Account<Bet>> }",
    );
    assert!(code == "None", "{code}");
}

#[test]
fn a_relation_compares_the_item_field_with_the_declared_account_at_the_items_slot() {
    let code = generated_check(
        "struct S { payer: Signer, owner: Signer, #[account(authority = owner)] rest: \
         Remaining<Account<Bet>> }",
    );
    assert!(code.contains("let __val = __item . authority"), "{code}");
    assert!(code.contains("address (& __accounts [1usize])"), "{code}");
    assert!(code.contains("Unauthorized . err (__slot)"), "{code}");
    assert!(
        code.contains("as naclac_lang :: prelude :: ItemCheck < Account < Bet > >"),
        "{code}"
    );
}

#[test]
fn a_relation_returns_its_custom_error() {
    let code = generated_check(
        "struct S { owner: Signer, #[account(authority = owner @ MyError::Wrong)] rest: \
         Remaining<Account<Bet>> }",
    );
    assert!(
        code.contains("return Err (MyError :: Wrong . into ())"),
        "{code}"
    );
    assert!(!code.contains("Unauthorized"), "{code}");
}

#[test]
fn token_and_mint_keys_return_their_custom_errors() {
    let code = generated_check(
        "struct S { #[account(mint(decimals = 6 @ MyError::Decimals, pausable = None @ \
         MyError::Pausable))] rest: Remaining<InterfaceAccount<Mint>> }",
    );
    for expected in [
        "ConstraintMintDecimals => MyError :: Decimals . into ()",
        "Some (MyError :: Pausable . into ())",
        "e . err (__slot)",
    ] {
        assert!(code.contains(expected), "{expected}\n{code}");
    }
}

#[test]
fn a_relation_target_must_be_a_declared_field() {
    let code = generated_check(
        "struct S { owner: Signer, #[account(authority = someone)] rest: \
         Remaining<Account<Bet>> }",
    );
    assert!(
        code.contains("relation target 'someone' on 'rest' is not a field"),
        "{code}"
    );
}

#[test]
fn a_relation_target_may_not_be_optional() {
    let code = generated_check(
        "struct S { owner: Option<Signer>, #[account(authority = owner)] rest: \
         Remaining<Account<Bet>> }",
    );
    assert!(
        code.contains("is optional, so an absent target has no address"),
        "{code}"
    );
}

#[test]
fn token_keys_check_each_item_with_the_declared_accounts_they_name() {
    let code = generated_check(
        "struct S { mint: Account<Mint>, authority: Signer, #[account(token::mint = mint, \
         token::authority = authority)] rest: Remaining<Account<TokenAccount>> }",
    );
    let mint = code.find(". mint (").unwrap();
    let authority = code.find(". authority (").unwrap();
    assert!(
        code[mint..].starts_with(". mint (naclac_lang :: prelude :: ConstraintValue"),
        "{code}"
    );
    assert!(
        code[mint..authority].contains("(& __accounts [0usize])"),
        "{code}"
    );
    assert!(
        code[authority..].contains("(& __accounts [1usize])"),
        "{code}"
    );
    assert!(
        code.contains("token_constraints :: token :: Constraint"),
        "{code}"
    );
    assert!(code.contains("check (__item ,"), "{code}");
    assert!(code.contains("e . err (__slot)"), "{code}");
    assert!(!code.contains("token_constraints :: mint"), "{code}");
}

#[test]
fn a_literal_mint_value_is_used_as_written() {
    let code = generated_check(
        "struct S { owner: Signer, #[account(mint::decimals = 6)] rest: \
         Remaining<Account<Mint>> }",
    );
    assert!(
        code.contains("token_constraints :: mint :: Constraint"),
        "{code}"
    );
    assert!(code.contains("into_value (& (6))"), "{code}");
}

#[test]
fn a_written_token_program_reaches_the_check_from_its_declared_slot() {
    let code = generated_check(
        "struct S { mint: Account<Mint>, token_program: Program<Token>, #[account(token::mint = \
         mint, token::token_program = token_program)] rest: Remaining<UncheckedAccount> }",
    );
    let program = code.find(". token_program (").unwrap();
    assert!(
        code[program..].contains("into_value (& (__accounts [1usize]))"),
        "{code}"
    );
    assert!(!code.contains("token_constraints :: mint"), "{code}");
}

#[test]
fn a_token_key_may_not_name_an_optional_account() {
    let code = generated_check(
        "struct S { mint: Option<Account<Mint>>, \
         #[account(token::mint = mint)] rest: Remaining<Account<TokenAccount>> }",
    );
    assert!(code.contains("`mint` names an optional account"), "{code}");
}

#[test]
fn namespace_checks_run_before_relations() {
    let code = generated_check(
        "struct S { mint: Account<Mint>, owner: Signer, #[account(owner_key = owner, \
         token::mint = mint)] rest: Remaining<Account<TokenAccount>> }",
    );
    let namespace = code.find("token_constraints :: token").unwrap();
    let relation = code.find("__item . owner_key").unwrap();
    assert!(namespace < relation, "{code}");
}

#[test]
fn an_owner_takes_a_custom_error() {
    let (_, remaining) = split(&fields_of(
        "struct S { #[account(owner = X @ MyError::Bad)] rest: Remaining<Account<Bet>> }",
    ))
    .unwrap();
    let remaining = remaining.unwrap();
    assert!(remaining.owner.is_some() && remaining.owner_error.is_some());
}
