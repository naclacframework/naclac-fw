//! Unit tests for `src/program/handler/args.rs`.

use {super::deserialize, std::collections::HashSet, syn::Ident};

struct Parsed {
    names: Vec<Ident>,
    types: Vec<syn::Type>,
}

fn parsed(args: &[(&str, &str)]) -> Parsed {
    Parsed {
        names: args
            .iter()
            .map(|(name, _)| syn::parse_str(name).unwrap())
            .collect(),
        types: args
            .iter()
            .map(|(_, ty)| syn::parse_str(ty).unwrap())
            .collect(),
    }
}

fn read(args: &[(&str, &str)]) -> (String, String) {
    let parsed = parsed(args);
    let names: Vec<&Ident> = parsed.names.iter().collect();
    let types: Vec<&syn::Type> = parsed.types.iter().collect();
    let code = deserialize(&names, &types, &HashSet::new(), 8);
    (
        code.deserialization.to_string(),
        code.slice_start.to_string(),
    )
}

#[test]
fn a_slice_argument_starts_right_after_the_other_arguments() {
    let (deserialization, slice_start) = read(&[("tag", "u64"), ("payload", "&[u8]")]);
    assert_eq!(slice_start, "__ix_offset");
    assert!(
        deserialization.contains("let mut __ix_offset"),
        "{deserialization}"
    );
    assert!(
        !deserialization.contains("compile_error"),
        "{deserialization}"
    );
}

#[test]
fn a_lone_slice_argument_starts_after_the_discriminator() {
    let (deserialization, slice_start) = read(&[("payload", "&[u8]")]);
    assert_eq!(slice_start, "8usize");
    assert!(
        !deserialization.contains("__ix_offset"),
        "{deserialization}"
    );
}

#[test]
fn a_slice_argument_that_is_not_last_is_a_compile_error() {
    let (deserialization, _) = read(&[("payload", "&[u8]"), ("tag", "u64")]);
    assert!(
        deserialization.contains("compile_error"),
        "{deserialization}"
    );
    assert!(
        deserialization.contains("must be the last argument"),
        "{deserialization}"
    );
}

#[test]
fn two_slice_arguments_are_a_compile_error() {
    let (deserialization, _) = read(&[("first", "&[u8]"), ("second", "&[u8]")]);
    assert!(
        deserialization.contains("compile_error"),
        "{deserialization}"
    );
}
