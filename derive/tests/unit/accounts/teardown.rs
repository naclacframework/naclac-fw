//! Unit tests for `src/accounts/teardown.rs`.

use {
    super::{migration_checks, mut_bump_writeback, save_logic},
    crate::accounts::{
        field::parser::{parse_struct_fields, ParsedField},
        layout::Layout,
    },
    quote::quote,
};

fn fields_of(fields: &str) -> Vec<ParsedField> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    parse_struct_fields(named).unwrap()
}

#[test]
fn a_closed_account_is_neither_saved_nor_given_its_bump() {
    let fields = fields_of(
        "#[account(mut)] p: Signer,
         #[account(mut, seeds = [SEED], bump, close = p)] closed: Account<A>,
         #[account(mut, seeds = [SEED], bump)] kept: Account<A>",
    );
    for layout in [Layout::Borsh, Layout::Wincode] {
        let saved: String = save_logic(&fields, layout, &quote! {})
            .iter()
            .map(|statement| statement.to_string())
            .collect();
        assert!(saved.contains("self . kept"), "{saved}");
        assert!(!saved.contains("self . closed"), "{saved}");
    }
    let bumps = mut_bump_writeback(&fields, &quote! {});
    assert_eq!(bumps.len(), 1);
    assert!(bumps[0].to_string().contains("self . kept"));
}

#[test]
fn only_a_migration_is_checked_for_being_migrated() {
    let fields = fields_of(
        "#[account(mut)] p: Signer,
         #[account(mut)] plain: Account<A>,
         #[account(mut, realloc::payer = p)] vault: Migration<A, B>,
         #[account(mut, realloc::payer = p)] boxed: Box<Migration<A, B>>,
         #[account(mut, realloc::payer = p)] maybe: Option<Migration<A, B>>,
         #[account(mut)] rejected: Migration<A, B>",
    );
    let checks: Vec<String> = migration_checks(&fields)
        .iter()
        .map(|statement| statement.to_string())
        .collect();
    assert_eq!(checks.len(), 3);
    assert_eq!(checks[0], "self . vault . check_migrated () ? ;");
    assert_eq!(checks[1], "self . boxed . check_migrated () ? ;");
    assert!(
        checks[2].contains("if let Some (__inner) = & self . maybe"),
        "{}",
        checks[2]
    );
}
