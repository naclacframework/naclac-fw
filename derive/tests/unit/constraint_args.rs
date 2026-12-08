//! Unit tests for `src/constraint_args.rs`.

use super::setters;

fn expand(source: &str) -> syn::Result<String> {
    let input: syn::ItemStruct = syn::parse_str(source).unwrap();
    setters(&input).map(|tokens| tokens.to_string().replace(' ', ""))
}

#[test]
fn each_option_field_gets_a_setter_taking_its_inner_type() {
    let source = "pub struct Args { pub mint: Option<Address>, pub decimals: Option<u8> }";
    let generated = expand(source).unwrap();
    let mint = "pubfnmint(mutself,value:Address)->Self";
    let decimals = "pubfndecimals(mutself,value:u8)->Self";
    let body = "self.mint=::core::option::Option::Some(value);self";

    assert!(generated.contains(mint), "{generated}");
    assert!(generated.contains(decimals), "{generated}");
    assert!(generated.contains(body), "{generated}");
    assert_eq!(generated.matches("#[inline(always)]").count(), 2);
}

#[test]
fn generics_and_lifetimes_are_kept_on_the_impl() {
    let source = "pub struct Args<'a, T: Copy> { pub view: Option<&'a T> }";
    let generated = expand(source).unwrap();
    let header = "impl<'a,T:Copy>Args<'a,T>";

    assert!(generated.contains(header), "{generated}");
    assert!(generated.contains("value:&'aT"), "{generated}");
}

#[test]
fn a_qualified_option_is_accepted() {
    let source = "pub struct Args { pub min: core::option::Option<u64> }";
    let generated = expand(source).unwrap();
    assert!(generated.contains("value:u64"), "{generated}");
}

#[test]
fn a_field_that_is_not_an_option_is_rejected() {
    let error = expand("pub struct Args { pub min: u64 }").unwrap_err();
    let message = error.to_string();
    let expected = "`min` must have type `Option<..>`";
    assert!(message.contains(expected), "{message}");
}

#[test]
fn a_tuple_struct_is_rejected() {
    let error = expand("pub struct Args(Option<u64>);").unwrap_err();
    let message = error.to_string();
    assert!(message.contains("named fields"), "{message}");
}
