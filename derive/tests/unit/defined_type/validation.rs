//! Unit tests for `src/defined_type/validation.rs`.

use {super::one_byte_tag_conflict, crate::common::cfg_gates};

fn conflict(source: &str) -> String {
    let input: syn::DeriveInput = syn::parse_str(source).unwrap();
    one_byte_tag_conflict(
        &input.ident,
        &input.attrs,
        &input.data,
        &cfg_gates::borsh(),
        &cfg_gates::wincode(),
    )
    .to_string()
}

#[test]
fn a_wider_repr_is_rejected_for_borsh_and_wincode() {
    for repr in ["u16", "u32", "i8"] {
        let output = conflict(&format!(
            "#[repr({repr})] enum Level {{ Low = 1, Mid = 2 }}"
        ));
        assert!(output.contains(&format!("#[repr({repr})]")), "{output}");
        assert!(
            output.contains("\"borsh\"") && output.contains("\"wincode\""),
            "{output}"
        );
        assert!(!output.contains("\"bytemuck\""), "{output}");
    }
}

#[test]
fn a_u8_repr_or_no_repr_with_one_byte_values_is_accepted() {
    assert!(conflict("#[repr(u8)] enum Color { Red, Blue = 7 }").is_empty());
    assert!(conflict("enum Color { Red, Green, Blue = 255 }").is_empty());
}

#[test]
fn a_discriminant_outside_one_byte_is_rejected() {
    assert!(conflict("enum Big { A = 300 }").contains("outside 0..=255"));
    assert!(conflict("enum Negative { A = -1 }").contains("outside 0..=255"));
}

#[test]
fn structs_are_never_rejected() {
    assert!(conflict("struct Limits { min: u64 }").is_empty());
}
