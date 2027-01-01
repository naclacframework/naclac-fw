//! `init`/`init_if_needed` account-creation codegen. Routes to the creating
//! constraint namespace (`namespace_create`, `plugin_init`) or plain system
//! program creation (`system_create`).

mod namespace_create;
mod plugin_init;
mod signer_seeds;
mod system_create;

pub(crate) use {
    plugin_init::Creation,
    signer_seeds::{loaded_signer, OWN_SIGNER},
};

use {
    crate::accounts::field::{
        builtin_namespaces,
        parser::{InitConfig, ParsedField},
    },
    proc_macro2::TokenStream,
    quote::quote,
    syn::Type,
};

/// Marker ident (`System`, `Token`, etc.) for `Program<M>`/`Interface<M>`.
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

fn create_call(
    field: &ParsedField,
    checked: TokenStream,
    unchecked: TokenStream,
    args: TokenStream,
) -> TokenStream {
    if field.is_init_unchecked {
        quote! { unsafe { #unchecked(#args) }?; }
    } else {
        quote! { #checked(#args)?; }
    }
}

fn mark_created(field: &ParsedField) -> TokenStream {
    match crate::accounts::field::checks::created_flag(field) {
        Some(flag) => quote! { #flag = true; },
        None => quote! {},
    }
}

/// Raw `accounts[pos]` reference when `expr` names a struct field, else `&#expr`.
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

fn payer_field<'a>(payer: &syn::Expr, all_fields: &'a [ParsedField]) -> Option<&'a ParsedField> {
    let syn::Expr::Path(path) = payer else {
        return None;
    };
    let ident = path.path.get_ident()?;
    all_fields.iter().find(|f| &f.ident == ident)
}

/// Emits creation logic for `init`/`init_if_needed`/`init_unchecked` fields.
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

    // Resolved by raw index so `payer` can be declared anywhere in the struct.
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
