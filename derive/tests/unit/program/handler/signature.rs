//! Unit tests for `src/program/handler/signature.rs`.

use super::{parse_signature, rewrite_signature};

fn signature_error(source: &str) -> String {
    let func: syn::ItemFn = syn::parse_str(source).unwrap();
    match parse_signature(&func) {
        Ok(_) => panic!("the signature must be rejected"),
        Err(err) => err.to_string(),
    }
}

#[test]
fn the_context_must_be_the_single_first_argument() {
    let message = signature_error("pub fn f(amount: u64, ctx: Context<A>) {}");
    assert!(message.contains("must come first"), "{message}");
    let message = signature_error("pub fn f(a: Context<A>, b: Context<B>) {}");
    assert!(message.contains("exactly one `Context`"), "{message}");
    let message = signature_error("pub fn f(amount: u64) {}");
    assert!(message.contains("must have a Context"), "{message}");
}

#[test]
fn arguments_must_be_plain_names() {
    let message = signature_error("pub fn f(ctx: Context<A>, _: u64) {}");
    assert!(message.contains("plain names"), "{message}");
    let message = signature_error("pub fn f(ctx: Context<A>, (a, b): (u64, u64)) {}");
    assert!(message.contains("plain names"), "{message}");
}

#[test]
fn a_written_limit_survives_the_rewrite() {
    let mut func: syn::ItemFn =
        syn::parse_str("pub fn f(ctx: Context<A>, v: ZcVec<u64, 8>, s: ZcString<32>) {}").unwrap();
    rewrite_signature(&mut func).unwrap();
    let emitted = quote::quote!(#func).to_string();
    assert!(emitted.contains("ZcVec < u64 , 8 >"), "{emitted}");
    assert!(emitted.contains("ZcString < 32 >"), "{emitted}");
}

#[test]
fn a_zc_vec_without_an_element_type_is_rejected() {
    let mut func: syn::ItemFn = syn::parse_str("pub fn f(ctx: Context<A>, v: ZcVec) {}").unwrap();
    let message = rewrite_signature(&mut func).unwrap_err().to_string();
    assert!(message.contains("needs an element type"), "{message}");
}
