//! Relational checks, run once every account of the struct is loaded:
//! `field = target` relations, comparing a field of one account's data with
//! another account's address. `owner = other_field` is checked as the account
//! loads (`address_owner`); only its optional-target rejection is here.

use {
    crate::accounts::field::parser::ParsedField,
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
};

/// The local recording whether this instruction created an `init_if_needed`
/// field's account, for a field with relations: a fresh account's data is
/// zeroed, so its relations are checked only when the account already existed.
/// `None` for every other field.
pub(crate) fn created_flag(field: &ParsedField) -> Option<syn::Ident> {
    (field.is_init_if_needed && !field.relations.is_empty())
        .then(|| format_ident!("__created_{}", field.ident))
}

/// The `let mut <flag> = false;` of every `created_flag`, placed before the
/// field loaders so a loader nested in an optional field's block can set it.
pub(crate) fn created_flag_decls(fields: &[ParsedField]) -> TokenStream {
    let flags = fields.iter().filter_map(created_flag);
    quote! { #( let mut #flags = false; )* }
}

/// Relational checks for every field of the struct.
///
/// Generates validation logic that runs *after* all accounts have been loaded into the instruction struct.
/// This is necessary for `field = target` relations, where one account's data must be compared against
/// the public key of another account in the struct.
///
/// On an optional field a check runs only when the account is present, like
/// every other constraint on it. A relation or owner whose target is an
/// optional account is a compile error: an absent target has no address to
/// compare against.
pub fn generate_relational_checks(fields: &[ParsedField], prefix: TokenStream) -> Vec<TokenStream> {
    let mut checks = Vec::new();

    for field in fields {
        let field_name = &field.ident;

        for config in &field.relations {
            let relation_field = &config.field;
            let target_expr = &config.target;

            let mut target_name = None;
            if let syn::Expr::Path(expr_path) = target_expr {
                if let Some(ident) = expr_path.path.get_ident() {
                    target_name = Some(ident.to_string());
                }
            }

            if let Some(ref target_str) = target_name {
                match fields.iter().find(|f| f.ident == target_str) {
                    None => {
                        let error_msg = format!(
                            "Naclac Error: relation target '{}' on '{}' is not a field of this \
                             struct.",
                            target_str, field_name
                        );
                        checks.push(quote! {
                            core::compile_error!(#error_msg);
                        });
                        continue;
                    }
                    Some(target) if target.is_optional => {
                        let error_msg = format!(
                            "Naclac Error: relation target '{}' on '{}' is optional, so an absent \
                             target has no address. Make it required, or check the relation in the \
                             handler.",
                            target_str, field_name
                        );
                        checks.push(quote! {
                            core::compile_error!(#error_msg);
                        });
                        continue;
                    }
                    Some(_) => {}
                }
            }

            if field.init_config.is_none() || field.is_init_if_needed {
                let idx = field.index;
                let error_logic = if let Some(custom_error) = &config.custom_error {
                    quote! { #custom_error.into() }
                } else {
                    quote! { naclac_lang::prelude::NaclacError::Unauthorized.err(#idx) }
                };

                // Account<T> implements Deref<Target=T> in both its Borsh and
                // zero-copy branches, so fields are reachable via auto-deref
                // regardless of backend.
                let check_logic = if field.is_optional {
                    quote! {
                        if let Some(__account) = &#prefix.#field_name {
                            let __val = __account.#relation_field;
                            let __target_key = (#prefix.#target_expr).address();
                            if __val != __target_key {
                                return Err(#error_logic);
                            }
                        }
                    }
                } else {
                    quote! {
                        let __val = #prefix.#field_name.#relation_field;
                        let __target_key = (#prefix.#target_expr).address();
                        if __val != __target_key {
                            return Err(#error_logic);
                        }
                    }
                };

                let check_logic = match created_flag(field) {
                    Some(flag) => quote! { if !#flag { #check_logic } },
                    None => check_logic,
                };
                checks.push(check_logic);
            }
        }

        if let Some(syn::Expr::Path(expr_path)) = &field.owner {
            if let Some(ident) = expr_path.path.get_ident() {
                if fields
                    .iter()
                    .any(|target| &target.ident == ident && target.is_optional)
                {
                    let error_msg = format!(
                        "Naclac Error: `owner = {}` on '{}' names an optional account, which \
                         has no address when absent. Make it required, or check the owner in \
                         the handler.",
                        ident, field_name
                    );
                    checks.push(quote! {
                        core::compile_error!(#error_msg);
                    });
                }
            }
        }
    }

    checks
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/checks/relational.rs"]
mod tests;
