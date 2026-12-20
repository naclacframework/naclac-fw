//! Constraints written as `namespace::key = value` on a field: one `check`
//! call per namespace, plus the argument and value-reference builders that
//! `init_cpi` shares for the creation path.

use {
    crate::accounts::field::{builtin_namespaces, parser::ParsedField},
    proc_macro2::{Ident, TokenStream},
    quote::quote,
};

/// Code for a field's `namespace::key = value` constraints, one group per
/// namespace. It sits after every core check of the field, so a constraint
/// only ever adds a check. The tokens keep the user's own spans so a mistake
/// points at the key.
pub(super) fn generate_plugin_checks(
    field: &ParsedField,
    all_fields: &[ParsedField],
) -> TokenStream {
    use quote::ToTokens;

    let mut groups: Vec<(syn::Path, Vec<(&Ident, &syn::Expr)>)> = Vec::new();
    for constraint in &field.plugin_constraints {
        if builtin_namespaces::of(constraint).is_some() {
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
        plugin_call_tokens(&namespace.to_token_stream(), members, field, all_fields)
    });
    quote! { #(#blocks)* }
}

/// One namespace's constraint on `field`: the namespace's `RULES` evaluated
/// while compiling (nothing is left in the program), then `Constraint::check`
/// on the loaded field with `Some(value)` for each key written and the
/// namespace's `Args` default for the rest, its error mapped to the field's
/// index. Each value goes through `ConstraintValue`, so its conversion is
/// decided by the type of the key's setter (`#[constraint_args]`). `Args` is
/// built as `<Args as Default>::default().key(value)..`, values in the order
/// written and evaluated in the surrounding function, so `?` in a value
/// works; the fully qualified `Default` cannot be captured by a key named
/// `default`.
pub(crate) fn plugin_call_tokens(
    namespace: &TokenStream,
    members: &[(&Ident, &syn::Expr)],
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
    )
}

/// One namespace's `RULES` evaluated while compiling for the keys in
/// `members`, then its `Constraint::check` on `account` (a reference to the
/// checked account) with `args`, its error given `index`.
pub(crate) fn constraint_check_tokens(
    namespace: &TokenStream,
    members: &[(&Ident, &syn::Expr)],
    phase: TokenStream,
    account: TokenStream,
    index: TokenStream,
    args: TokenStream,
) -> TokenStream {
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
        .map_err(|e| e.err(#index))?;
    }
}

/// A namespace's `Args` built from `members`:
/// `<Args as Default>::default().key(value)..`, values in the order written,
/// each converted by `ConstraintValue` to the type its setter takes.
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
        let source = reference(value);
        quote! { naclac_lang::prelude::ConstraintValue::into_value(#source) }
    });
    quote! {
        <#namespace::Args as ::core::default::Default>::default() #(.#keys(#values))*
    }
}

/// A reference to a constraint value: the raw account slot or the loaded
/// local of the field it names (`field_reference`), else the expression as
/// written.
fn value_reference(expr: &syn::Expr, all_fields: &[ParsedField]) -> TokenStream {
    if let syn::Expr::Path(expr_path) = expr {
        if let Some(ident) = expr_path.path.get_ident() {
            if let Some(reference) = field_reference(ident, all_fields) {
                return reference;
            }
        }
    }
    quote! { &(#expr) }
}

/// A reference to the field named `ident`, from which its address can be
/// read: the raw `accounts[idx]` slot for an account wrapper or `UncheckedAccount`
/// (valid wherever the field is declared), else the field's loaded local.
/// `None` when no field has that name.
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
