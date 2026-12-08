//! Unit tests for `src/system/float_ban.rs`.

use {super::FloatBanVisitor, quote::ToTokens, std::collections::HashSet, syn::visit::Visit};

fn visit(source: &str, generics: &[&str]) -> FloatBanVisitor {
    let function: syn::ItemFn = syn::parse_str(source).unwrap();
    let mut visitor = FloatBanVisitor {
        errors: Vec::new(),
        generics: generics
            .iter()
            .map(|g| g.to_string())
            .collect::<HashSet<_>>(),
        probed: Vec::new(),
    };
    visitor.visit_item_fn(&function);
    visitor
}

fn probed(visitor: &FloatBanVisitor) -> Vec<String> {
    visitor
        .probed
        .iter()
        .map(|ty| ty.to_token_stream().to_string().replace(' ', ""))
        .collect()
}

#[test]
fn a_named_float_is_an_error_and_other_names_are_probed() {
    let visitor = visit(
        "fn f(a: f64, b: Price, c: Vec<Amount>, d: u64) -> Result<crate::Out> { Ok(x) }",
        &[],
    );
    assert!(visitor.errors.len() == 1);
    let probed = probed(&visitor);
    assert!(probed.contains(&"Price".to_string()), "{probed:?}");
    assert!(probed.contains(&"Amount".to_string()), "{probed:?}");
    assert!(probed.contains(&"crate::Out".to_string()), "{probed:?}");
    assert!(!probed.contains(&"u64".to_string()), "{probed:?}");
    assert!(!probed.iter().any(|ty| ty.contains('<')), "{probed:?}");
}

#[test]
fn the_functions_generics_and_self_are_not_probed() {
    let visitor = visit(
        "fn f<T>(a: T, b: Self, c: T::Out) -> Result<()> { Ok(()) }",
        &["T"],
    );
    assert!(probed(&visitor).is_empty(), "{:?}", probed(&visitor));
}
