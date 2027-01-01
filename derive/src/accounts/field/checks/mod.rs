//! Two-phase constraint checks: `generate_security_checks` runs during field
//! loading, and `generate_relational_checks` runs after all fields load.

mod address_owner;
mod header;
mod namespaces;
pub(in crate::accounts) mod pda;
mod plugin;
mod relational;
mod seeds;

use {
    crate::accounts::field::{builtin_namespaces, parser::ParsedField},
    pda::PdaChecks,
    proc_macro2::TokenStream,
    quote::quote,
    syn::spanned::Spanned,
};

pub(crate) use {
    address_owner::{decode_owner_literal, relational_field_index},
    plugin::{args_tokens, constraint_check_tokens, plugin_args_tokens, value_reference},
    relational::{created_flag, created_flag_decls, generate_relational_checks},
    seeds::{mentions_any_name, seed_binding_tokens, typed_seeds_call},
};

/// The error a failed check returns: the `custom` one written after `@`, or `default`.
pub(crate) fn error_or(custom: &Option<syn::Expr>, default: TokenStream) -> TokenStream {
    match custom {
        Some(custom) => quote! { #custom.into() },
        None => default,
    }
}

/// Names unavailable at compile time (fields, `#[instruction(..)]` args, `program_id`).
pub(crate) fn runtime_names(
    fields: &[ParsedField],
    instruction_args: &[syn::Ident],
) -> Vec<String> {
    fields
        .iter()
        .map(|field| field.ident.to_string())
        .chain(instruction_args.iter().map(ToString::to_string))
        .chain(std::iter::once("program_id".to_string()))
        .collect()
}

/// Returns `(metadata_checks, constraint_checks)` spanned to the triggering
/// attribute (pre-load and post-load respectively).
pub fn generate_security_checks(
    field: &ParsedField,
    all_fields: &[ParsedField],
    runtime_names: &[String],
) -> (TokenStream, TokenStream) {
    let mut metadata_checks = Vec::new();
    let mut constraint_checks = Vec::new();

    metadata_checks.extend(header::header_checks(field));
    metadata_checks.extend(address_owner::address_checks(field, all_fields));
    metadata_checks.extend(address_owner::owner_checks(field, all_fields));

    match pda::pda_checks(field, runtime_names) {
        Some(PdaChecks::Metadata(tokens)) => metadata_checks.push(tokens),
        Some(PdaChecks::Constraint(tokens)) => constraint_checks.push(tokens),
        None => {}
    }

    constraint_checks.extend(namespaces::namespace_checks(field, all_fields));

    let field_span = field.ident.span();
    let metadata_checks_span = field
        .address
        .as_ref()
        .map(|a| a.span())
        .or_else(|| field.owner.as_ref().map(|o| o.span()))
        .unwrap_or(field_span);
    let constraint_checks_span = field
        .pda_seed
        .as_ref()
        .map(|s| s.span())
        .or_else(|| builtin_namespaces::check_span(field))
        .unwrap_or(field_span);

    let core_checks = set_span_recur(quote! { #(#constraint_checks)* }, constraint_checks_span);
    let plugin_checks = plugin::generate_plugin_checks(field, all_fields);

    (
        set_span_recur(quote! { #(#metadata_checks)* }, metadata_checks_span),
        quote! { #core_checks #plugin_checks },
    )
}

fn set_span_recur(tokens: TokenStream, span: proc_macro2::Span) -> TokenStream {
    tokens
        .into_iter()
        .map(|mut tree| match &mut tree {
            proc_macro2::TokenTree::Group(group) => {
                let delim = group.delimiter();
                let stream = set_span_recur(group.stream(), span);
                let mut new_group = proc_macro2::Group::new(delim, stream);
                new_group.set_span(span);
                proc_macro2::TokenTree::Group(new_group)
            }
            _ => {
                tree.set_span(span);
                tree
            }
        })
        .collect()
}
