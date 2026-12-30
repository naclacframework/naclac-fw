//! Unit tests for `src/type_classify.rs`.

use {
    super::{account_inner_type, is_fixed_size_scalar, migration_types},
    quote::ToTokens,
    syn::{parse_str, Type},
};

#[test]
fn only_scalars_and_arrays_of_them_have_a_fixed_size() {
    for (ty, expected) in [
        ("u64", true),
        ("bool", true),
        ("Address", true),
        ("[u8; 32]", true),
        ("[[u16; 2]; 3]", true),
        ("Vec<u8>", false),
        ("String", false),
        ("Option<u64>", false),
        ("[String; 2]", false),
        ("&'static str", false),
        ("Stats", false),
    ] {
        let parsed: Type = parse_str(ty).unwrap();
        assert_eq!(is_fixed_size_scalar(&parsed), expected, "{ty}");
    }
}

fn inner(ty: &str) -> Option<String> {
    let ty: Type = parse_str(ty).unwrap();
    account_inner_type(&ty).map(|inner| inner.to_token_stream().to_string())
}

#[test]
fn the_account_type_is_read_through_boxes() {
    let vault = Some("Vault");
    assert_eq!(inner("Account<Vault>").as_deref(), vault);
    assert_eq!(inner("Box<Account<Vault>>").as_deref(), vault);
    assert_eq!(inner("Box<Box<Account<Vault>>>").as_deref(), vault);
}

#[test]
fn other_types_have_no_account_type() {
    assert_eq!(inner("UncheckedAccount"), None);
    assert_eq!(inner("InterfaceAccount<Mint>"), None);
    assert_eq!(inner("Signer"), None);
    assert_eq!(inner("Program<System>"), None);
}

#[test]
fn the_types_of_a_migration_are_read_through_boxes() {
    for (ty, expected) in [
        ("Migration<Old, New>", Some("Old New")),
        ("Box<Migration<Old, New>>", Some("Old New")),
        ("Migration<Old>", None),
        ("Account<Old>", None),
        ("Signer", None),
    ] {
        let parsed: Type = parse_str(ty).unwrap();
        let types = migration_types(&parsed).map(|(old, new)| quote::quote!(#old #new).to_string());
        assert_eq!(types.as_deref(), expected, "{ty}");
    }
}
