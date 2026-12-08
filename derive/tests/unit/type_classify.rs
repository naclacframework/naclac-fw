//! Unit tests for `src/type_classify.rs`.

use {
    super::account_inner_type,
    quote::ToTokens,
    syn::{parse_str, Type},
};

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
