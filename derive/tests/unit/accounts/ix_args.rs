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

#[test]
fn a_slice_argument_must_be_last() {
    let message = args("#[instruction(rest: &[u8], id: u64)]")
        .parse_error
        .expect("a slice before another argument must be rejected")
        .to_string();
    assert!(message.contains("must be the last argument"), "{message}");
    let valid = args("#[instruction(id: u64, rest: &[u8])]");
    assert!(valid.parse_error.is_none());
}

#[test]
fn a_slice_argument_borrows_the_unread_data_in_every_layout() {
    use super::Layout;

    let parsed = args("#[instruction(id: u64, rest: &[u8])]");
    for layout in [Layout::ZeroCopy, Layout::Borsh, Layout::Wincode] {
        let code = parsed.deserializer(layout).to_string();
        assert!(code.contains("let rest"), "{code}");
        assert!(!code.contains("rest : & [u8] = naclac"), "{code}");
    }
    let borsh = parsed.deserializer(Layout::Borsh).to_string();
    assert!(borsh.contains("let rest : & [u8] = __r"), "{borsh}");
}

#[test]
fn a_lone_slice_argument_needs_no_mutable_reader() {
    use super::Layout;

    let parsed = args("#[instruction(rest: &[u8])]");
    for layout in [Layout::Borsh, Layout::Wincode] {
        let code = parsed.deserializer(layout).to_string();
        assert!(!code.contains("let mut __r"), "{code}");
    }
}
