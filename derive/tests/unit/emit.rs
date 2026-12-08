//! Unit tests for `src/emit.rs`.

use {
    super::build_event,
    proc_macro2::{Ident, Span},
};

fn built(source: &str) -> String {
    let event: syn::Expr = syn::parse_str(source).unwrap();
    build_event(event, &Ident::new("__event", Span::call_site())).to_string()
}

#[test]
fn a_struct_literal_starts_from_default_and_converts_each_field() {
    let code = built("Swap { amount, fee: 2 }");
    assert!(
        code.contains("let mut __event = < Swap as core :: default :: Default > :: default ()"),
        "{code}"
    );
    assert!(
        code.contains("__event . amount = (amount) . into () ;"),
        "{code}"
    );
    assert!(code.contains("__event . fee = (2) . into () ;"), "{code}");
}

#[test]
fn a_literal_with_a_base_or_any_other_expression_is_taken_as_written() {
    for source in ["Swap { amount, ..base }", "event_value", "make_event(1)"] {
        let code = built(source);
        assert!(code.starts_with("let __event ="), "{code}");
        assert!(!code.contains("Default"), "{code}");
    }
}
