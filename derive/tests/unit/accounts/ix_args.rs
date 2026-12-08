//! Unit tests for `src/accounts/ix_args.rs`.

use super::InstructionArgs;

fn args(attribute: &str) -> InstructionArgs {
    let item: syn::ItemStruct = syn::parse_str(&format!("{attribute} struct S {{}}")).unwrap();
    InstructionArgs::parse(&item.attrs)
}

#[test]
fn plain_names_are_read_in_order() {
    let parsed = args("#[instruction(id: u64, mut amount: u32)]");
    assert!(parsed.parse_error.is_none());
    let names: Vec<String> = parsed.names.iter().map(ToString::to_string).collect();
    assert_eq!(names, ["id", "amount"]);
}

#[test]
fn an_argument_that_is_not_a_plain_name_is_rejected() {
    for attribute in [
        "#[instruction(_: u8, id: u64)]",
        "#[instruction((a, b): (u8, u8), id: u64)]",
    ] {
        let message = args(attribute)
            .parse_error
            .expect("the argument must be rejected")
            .to_string();
        assert!(
            message.contains("must be plain names"),
            "{attribute}: {message}"
        );
    }
}
