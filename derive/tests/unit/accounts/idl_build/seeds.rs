//! Unit tests for `src/accounts/idl_build/seeds.rs`.

use {super::build_idl_seed_expr, crate::accounts::field::parser::parse_struct_fields};

#[test]
fn a_seed_read_from_a_boxed_account_names_the_account_type() {
    let item: syn::ItemStruct = syn::parse_str(
        "struct S { #[account(seeds = [pool.authority.as_ref()], bump)] vault: Account<Vault>, \
         pool: Box<Account<Pool>> }",
    )
    .unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    let fields = parse_struct_fields(named).unwrap();
    let names: Vec<String> = fields.iter().map(|f| f.ident.to_string()).collect();
    let seed: syn::Expr = syn::parse_str("pool.authority.as_ref()").unwrap();
    let code = build_idl_seed_expr(&seed, &names, &[], &fields).to_string();
    assert!(
        code.contains("account_type : Some (\"Pool\" . into ())"),
        "{code}"
    );
}

#[test]
fn a_name_that_is_not_a_field_or_argument_is_a_constant_whatever_its_spelling() {
    let seed: syn::Expr = syn::parse_str("fee_account.as_ref()").unwrap();
    let code = build_idl_seed_expr(&seed, &["vault".to_string()], &[], &[]).to_string();
    assert!(code.contains("IdlSeedBuild :: Const"), "{code}");
    assert!(!code.contains("IdlSeedBuild :: Account"), "{code}");
}
