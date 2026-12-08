//! Unit tests for `src/common/arg_read.rs`.

use {
    super::zero_copy_read,
    proc_macro2::{Ident, Span},
    quote::quote,
};

fn read(ty: &str, heap_allowed: bool) -> String {
    let ty: syn::Type = syn::parse_str(ty).unwrap();
    let name = Ident::new("value", Span::call_site());
    zero_copy_read(
        &name,
        &ty,
        &quote! { data },
        &quote! { *offset },
        heap_allowed,
    )
    .to_string()
}

#[test]
fn a_fixed_size_value_is_read_through_naclac_args_at_the_offset_place() {
    let code = read("u64", false);
    assert!(code.starts_with("let value = {"), "{code}");
    assert!(
        code.contains("< u64 as naclac_lang :: prelude :: NaclacArgs > :: naclac_deserialize (data , & mut * offset) ?"),
        "{code}"
    );
}

#[test]
fn every_length_prefixed_value_bounds_its_end_with_checked_add() {
    for ty in ["ZcVec<u64>", "ZcString", "Vec<u8>", "Vec<u64>", "String"] {
        let code = read(ty, true);
        assert!(
            code.contains("(* offset) . checked_add (__len)"),
            "{ty}: {code}"
        );
        assert!(code.contains("* offset = __end"), "{ty}: {code}");
    }
}

#[test]
fn a_list_of_variable_items_reads_an_element_count() {
    let code = read("Vec<Vec<u8>>", true);
    assert!(
        code.contains("read_length_prefixed_items (data , & mut * offset , __len)"),
        "{code}"
    );
}

#[test]
fn a_heap_collection_warns_unless_allowed() {
    assert!(read("Vec<u64>", false).contains("deprecated"));
    assert!(read("String", false).contains("deprecated"));
    assert!(!read("Vec<u64>", true).contains("deprecated"));
    assert!(!read("ZcVec<u64>", false).contains("deprecated"));
}

#[test]
fn a_collection_without_an_element_type_does_not_compile() {
    assert!(read("Vec", true).contains("`Vec` needs an element type"));
    assert!(read("ZcVec", true).contains("`ZcVec` needs an element type"));
}
