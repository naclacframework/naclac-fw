//! Unit tests for `src/accounts/field/realloc.rs`.

use {
    super::{generate_any_of_space_expr, generate_grow_logic, generate_shrink_logic},
    crate::accounts::field::parser::{parse_struct_fields, ParsedField},
    proc_macro2::{Ident, Span},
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
fn a_realloc_grows_the_loaded_struct_and_shrinks_in_teardown() {
    let fields = fields_of(
        "#[account(mut)] p: Signer,
         #[account(mut, realloc = 80, realloc::payer = p)] a: Account<A>,
         #[account(mut)] b: Account<B>",
    );
    let grow = generate_grow_logic(&fields, &quote! { __me }, &quote! { __bumps });
    assert_eq!(grow.len(), 1);
    let grow = grow[0].to_string();
    let call = "grow_with_rent (__target , & mut __me . p , __bumps . __realloc_space_a)";
    assert!(grow.contains(call), "{grow}");
    assert!(grow.contains("AccountDataTooSmall"), "{grow}");
    assert!(!grow.contains("shrink_with_rent"), "{grow}");

    let shrink = generate_shrink_logic(&fields);
    assert_eq!(shrink.len(), 1);
    let shrink = shrink[0].to_string();
    let call = "shrink_with_rent (__target , & mut self . p , bumps . __realloc_space_a)";
    assert!(shrink.contains(call), "{shrink}");
    assert!(!shrink.contains("grow_with_rent"), "{shrink}");
}

#[test]
fn any_of_sizes_a_match_by_the_types_space_in_every_layout() {
    let global: syn::Type = syn::parse_str("Global").unwrap();
    let curve: syn::Type = syn::parse_str("Curve").unwrap();
    let field = Ident::new("a", Span::call_site());
    let code = generate_any_of_space_expr(&field, &[global, curve], 0, false).to_string();
    assert!(code.contains("< Global > :: SPACE"), "{code}");
    assert!(code.contains("< Curve > :: SPACE"), "{code}");
    assert!(!code.contains("size_of"), "{code}");
}

#[test]
fn a_field_with_an_error_gets_no_resize_code() {
    let fields = fields_of(
        "#[account(mut)] p: Option<Signer>,
         #[account(mut, realloc = 80, realloc::payer = p)] a: Account<A>",
    );
    assert!(fields[1].parse_error.is_some());
    assert!(generate_grow_logic(&fields, &quote! { __me }, &quote! { __bumps }).is_empty());
    assert!(generate_shrink_logic(&fields).is_empty());
}

#[test]
fn a_migration_is_resized_to_no_less_than_its_new_type() {
    let fields = fields_of(
        "#[account(mut)] p: Signer,
         #[account(mut, realloc = 80, realloc::payer = p)] a: Migration<Old, New>",
    );
    let grow = generate_grow_logic(&fields, &quote! { __me }, &quote! { __bumps });
    let grow = grow[0].to_string();
    assert!(
        grow.contains("__realloc_space_a < < New > :: SPACE"),
        "{grow}"
    );
    assert_eq!(generate_shrink_logic(&fields).len(), 1);
}
