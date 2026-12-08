//! Unit tests for `src/defined_type/zero_copy.rs`.

use super::variant;

fn expansion(source: &str) -> String {
    let mut input: syn::DeriveInput = syn::parse_str(source).unwrap();
    variant(&mut input, &proc_macro2::TokenStream::new()).to_string()
}

#[test]
fn an_enum_without_an_integer_repr_is_rejected() {
    let output = expansion("enum Mode { Off, On }");
    assert!(output.contains("needs an explicit"), "{output}");
}

#[test]
fn an_enum_with_an_integer_repr_is_accepted() {
    let output = expansion("#[repr(u16)] enum Mode { Off, On }");
    assert!(!output.contains("needs an explicit"), "{output}");
}
