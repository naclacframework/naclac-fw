//! Code generated for the `init` / `init_if_needed` constraint: the CPI that
//! creates a field's account. `generate_init_cpi` validates the field, then
//! hands over to the constraint namespace that creates it
//! (`namespace_create`, `plugin_init`) or, with none, to the plain system
//! program `create_account` path (`system_create`).

mod namespace_create;
mod plugin_init;
mod signer_seeds;
mod system_create;

use {
    crate::accounts::field::{
        builtin_namespaces,
        parser::{InitConfig, ParsedField},
    },
    proc_macro2::TokenStream,
    quote::quote,
    syn::Type,
};

/// Returns the marker ident (e.g. `System`, `Token`, `Token2022`,
/// `AssociatedToken`, `TokenInterface`) for a field typed `Program<Marker>`
/// or `Interface<Marker>`, or `None` for any other type.
pub(crate) fn program_marker_ident(ty: &Type) -> Option<String> {
    if let Type::Path(type_path) = ty {
        let segment = type_path.path.segments.last()?;
        if segment.ident == "Program" || segment.ident == "Interface" {
            if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                for arg in &args.args {
                    if let syn::GenericArgument::Type(Type::Path(inner_path)) = arg {
                        return inner_path.path.segments.last().map(|s| s.ident.to_string());
                    }
                }
            }
        }
    }
    None
}

/// `<flag> = true;` for a field whose `created_flag` exists, placed where its
/// account is created; empty otherwise.
fn mark_created(field: &ParsedField) -> TokenStream {
    match crate::accounts::field::checks::created_flag(field) {
        Some(flag) => quote! { #flag = true; },
        None => quote! {},
    }
}

/// A reference to the account `expr` names: its raw slot in `accounts` when it is
/// a field of the struct, else the expression as written.
fn get_account_reference(expr: &syn::Expr, all_fields: &[ParsedField]) -> TokenStream {
    if let syn::Expr::Path(expr_path) = expr {
        if let Some(ident) = expr_path.path.get_ident() {
            if let Some(pos) = all_fields.iter().position(|f| &f.ident == ident) {
                return quote! { &accounts[#pos] };
            }
        }
    }
    quote! { &#expr }
}

/// What every way of creating an account needs: the field, the struct's other
/// fields, the `init` options, the payer, the PDA signer seeds and the index of
/// the system program account.
struct InitCtx<'a> {
    field: &'a ParsedField,
    all_fields: &'a [ParsedField],
    init_config: &'a InitConfig,
    payer_ref: TokenStream,
    payer_field: Option<&'a ParsedField>,
    signer_seeds_logic: TokenStream,
    create_signer_seeds_logic: TokenStream,
    system_program_idx: usize,
}

/// The field `payer` names when it is a bare field name.
fn payer_field<'a>(payer: &syn::Expr, all_fields: &'a [ParsedField]) -> Option<&'a ParsedField> {
    let syn::Expr::Path(path) = payer else {
        return None;
    };
    let ident = path.path.get_ident()?;
    all_fields.iter().find(|f| &f.ident == ident)
}

/// Generates the creation logic for `#[account(init, ...)]` and
/// `#[account(init_if_needed, ...)]`, empty for a field with neither.
///
/// It delegates to `pinocchio_system` or the standard Solana program
/// depending on the active compilation target, handles space calculation and
/// the lamport transfer, and injects the zero-copy discriminator.
pub fn generate_init_cpi(field: &ParsedField, all_fields: &[ParsedField]) -> TokenStream {
    let init_config = match &field.init_config {
        Some(config) => config,
        None => return quote! {},
    };

    let creator_accepts_extra_accounts = builtin_namespaces::creator(field)
        .is_some_and(|(_, create)| create.extra_accounts.is_some());
    if field.extra_accounts.is_some() && !creator_accepts_extra_accounts {
        return syn::Error::new_spanned(&field.ident, builtin_namespaces::EXTRA_ACCOUNTS_ELSEWHERE)
            .to_compile_error();
    }

    // The payer is resolved by raw index into the accounts slice, not by a
    // typed local, so it can be declared anywhere in the struct.
    let payer_ref = get_account_reference(&init_config.payer, all_fields);
    let payer_field = payer_field(&init_config.payer, all_fields);
    let signer_seeds_logic = signer_seeds::signer_seeds_tokens(field);
    let create_signer_seeds_logic = signer_seeds::create_signer_seeds_tokens(field, payer_field);

    let system_program_idx = match all_fields
        .iter()
        .position(|f| program_marker_ident(&f.ty).as_deref() == Some("System"))
    {
        Some(idx) => idx,
        None => {
            return syn::Error::new_spanned(
                &field.ident,
                "Naclac Error: `init` needs a `Program<System>` field in the Accounts struct.",
            )
            .to_compile_error();
        }
    };

    let ctx = InitCtx {
        field,
        all_fields,
        init_config,
        payer_ref,
        payer_field,
        signer_seeds_logic,
        create_signer_seeds_logic,
        system_program_idx,
    };
    match builtin_namespaces::creator(field) {
        Some((namespace, create)) => namespace_create::tokens(&ctx, namespace, create),
        None => system_create::tokens(&ctx),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/init_cpi/mod.rs"]
mod tests;
