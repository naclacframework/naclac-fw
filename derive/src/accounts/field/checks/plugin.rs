//! Constraints written as `namespace::key = value` on a field: one `check`
//! call per namespace, plus the argument and value-reference builders that
//! `init_cpi` shares for the creation path.

use {
    crate::accounts::field::{
        builtin_namespaces::{self, extensions::typed_none_or},
        parser::ParsedField,
    },
    proc_macro2::{Ident, TokenStream},
    quote::quote,
};

/// Emits post-core-check calls for each non-builtin `namespace::key` group.
pub(super) fn generate_plugin_checks(
    field: &ParsedField,
    all_fields: &[ParsedField],
) -> TokenStream {
    use quote::ToTokens;

    let mut groups: Vec<(syn::Path, Vec<(&Ident, &syn::Expr)>)> = Vec::new();
    for constraint in &field.plugin_constraints {
        if builtin_namespaces::is_builtin(constraint) {
            continue;
        }
        let written = constraint.namespace.to_token_stream().to_string();
        let member = (&constraint.key, &constraint.value);
        match groups
            .iter_mut()
            .find(|(namespace, _)| namespace.to_token_stream().to_string() == written)
        {
            Some((_, members)) => members.push(member),
            None => groups.push((constraint.namespace.clone(), vec![member])),
        }
    }

    let blocks = groups.iter().map(|(namespace, members)| {
        plugin_call_tokens(
            &namespace.to_token_stream(),
            members,
            &[],
            field,
            all_fields,
        )
    });
    quote! { #(#blocks)* }
}

/// Evaluates `namespace::RULES` at compile time and calls `Constraint::check`
/// using `<Args as Default>::default()` (qualified so a `default` key cannot
/// shadow it). Values convert via `ConstraintValue` in written order.
/// `own_errors` are as in `map_error`.
pub(crate) fn plugin_call_tokens(
    namespace: &TokenStream,
    members: &[(&Ident, &syn::Expr)],
    own_errors: &[(Ident, &syn::Expr)],
    field: &ParsedField,
    all_fields: &[ParsedField],
) -> TokenStream {
    let phase = if field.init_config.is_some() {
        quote! { Init }
    } else {
        quote! { Check }
    };
    let field_ident = &field.ident;
    let idx = field.index;
    let args = plugin_args_tokens(namespace, members, all_fields);
    constraint_check_tokens(
        namespace,
        members,
        phase,
        quote! { &#field_ident },
        quote! { #idx },
        args,
        own_errors,
    )
}

/// The closure that makes a check's `NaclacError` the instruction's error: the one of `own_errors`
/// that replaces it, else the framework's for the account at `index`.
fn map_error(own_errors: &[(Ident, &syn::Expr)], index: &TokenStream) -> TokenStream {
    if own_errors.is_empty() {
        return quote! { |e| e.err(#index) };
    }
    let arms = own_errors.iter().map(|(replaced, own)| {
        quote! { naclac_lang::prelude::NaclacError::#replaced => #own.into(), }
    });
    quote! {
        |e| -> naclac_lang::prelude::ProgramError {
            match e {
                #(#arms)*
                e => e.err(#index),
            }
        }
    }
}

pub(crate) fn constraint_check_tokens(
    namespace: &TokenStream,
    members: &[(&Ident, &syn::Expr)],
    phase: TokenStream,
    account: TokenStream,
    index: TokenStream,
    args: TokenStream,
    own_errors: &[(Ident, &syn::Expr)],
) -> TokenStream {
    let map_error = map_error(own_errors, &index);
    let key_names = members.iter().map(|(key, _)| key.to_string());
    quote! {
        const _: () = #namespace::RULES.check(
            &[#(#key_names),*],
            naclac_lang::prelude::ConstraintPhase::#phase,
        );
        <#namespace::Constraint as naclac_lang::prelude::AccountConstraint<_>>::check(
            #account,
            &#args,
        )
        .map_err(#map_error)?;
    }
}

pub(crate) fn plugin_args_tokens(
    namespace: &TokenStream,
    members: &[(&Ident, &syn::Expr)],
    all_fields: &[ParsedField],
) -> TokenStream {
    args_tokens(namespace, members, |value| {
        value_reference(value, all_fields)
    })
}

/// `plugin_args_tokens` with each value's reference given by `reference`.
pub(crate) fn args_tokens(
    namespace: &TokenStream,
    members: &[(&Ident, &syn::Expr)],
    reference: impl Fn(&syn::Expr) -> TokenStream,
) -> TokenStream {
    let keys = members.iter().map(|(key, _)| *key);
    let values = members.iter().map(|(_, value)| {
        let source = typed_none_or(value, reference(value));
        quote! { naclac_lang::prelude::ConstraintValue::into_value(#source) }
    });
    quote! {
        <#namespace::Args as ::core::default::Default>::default() #(.#keys(#values))*
    }
}

/// A reference to a constraint value: the raw account slot or the loaded
/// local of the field it names (`field_reference`), else the expression as
/// written.
pub(crate) fn value_reference(expr: &syn::Expr, all_fields: &[ParsedField]) -> TokenStream {
    if let syn::Expr::Path(expr_path) = expr {
        if let Some(ident) = expr_path.path.get_ident() {
            if let Some(reference) = field_reference(ident, all_fields) {
                return reference;
            }
        }
    }
    quote! { &(#expr) }
}

/// Uses the raw `accounts[idx]` slot for wrappers/`UncheckedAccount`, else the loaded local.
fn field_reference(ident: &Ident, all_fields: &[ParsedField]) -> Option<TokenStream> {
    let pos = all_fields.iter().position(|f| &f.ident == ident)?;
    let target_field = &all_fields[pos];
    if crate::type_classify::is_account_wrapper(&target_field.ty)
        || crate::type_classify::is_exactly(&target_field.ty, "UncheckedAccount")
    {
        Some(quote! { &accounts[#pos] })
    } else {
        Some(quote! { &#ident })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/checks/plugin.rs"]
mod tests;
