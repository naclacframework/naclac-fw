//! Unit tests for `src/accounts/field/realloc.rs`.

use {
    super::generate_any_of_space_expr,
    proc_macro2::{Ident, Span},
};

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
