//! Turns the seed expressions of a `#[account(seeds = [...])]` PDA into the
//! `idl-build` tokens that describe them: a literal, an instruction argument,
//! an account field, or a spliced constant.

use {crate::accounts::field::parser, quote::quote};

fn literal_seed_tokens(value: &[u8]) -> proc_macro2::TokenStream {
    quote! {
        naclac_lang::naclac_idl::idl_build_accounts::IdlSeedBuild::Const {
            value: vec![#(#value),*],
            name: None,
            constant: None,
        }
    }
}

/// Splices an unresolved seed expression into generated `idl-build` code so
/// rustc evaluates it, recording the constant's name when it is a path.
pub(super) fn splice_const_fallback(expr: &syn::Expr) -> proc_macro2::TokenStream {
    let constant_path = Some(crate::accounts::field::checks::pda::peeled_seed_root(expr))
        .filter(|root| matches!(root, syn::Expr::Path(_)));
    let (name_tokens, constant_tokens) = match constant_path {
        Some(syn::Expr::Path(path)) => {
            let Some(last) = path.path.segments.last() else {
                return syn::Error::new_spanned(
                    path,
                    "Naclac Error: a seed path must have at least one segment.",
                )
                .to_compile_error();
            };
            let name = last.ident.to_string();
            (
                quote! { Some(#name.into()) },
                quote! {
                    Some(naclac_lang::naclac_idl::idl_type::constant_of(
                        #name,
                        vec![],
                        &#path,
                    ))
                },
            )
        }
        _ => (quote! { None }, quote! { None }),
    };
    quote! {
        naclac_lang::naclac_idl::idl_build_accounts::IdlSeedBuild::Const {
            value: AsRef::<[u8]>::as_ref(&(#expr)).to_vec(),
            name: #name_tokens,
            constant: #constant_tokens,
        }
    }
}

/// Classifies a named seed as an instruction arg, account field, or constant;
/// fills `account_type` for dotted paths so `#[program]` resolves subfield types.
fn classify_named_seed(
    path: &str,
    root: &str,
    original_expr: &syn::Expr,
    account_names: &[String],
    instr_names: &[syn::Ident],
    parsed_fields: &[parser::ParsedField],
) -> proc_macro2::TokenStream {
    if instr_names.iter().any(|n| n == root) {
        return quote! { naclac_lang::naclac_idl::idl_build_accounts::IdlSeedBuild::Arg { path: #path.into() } };
    }
    if account_names.iter().any(|n| n == root) {
        let account_type_tokens = if path.contains('.') {
            let ty_name = parsed_fields
                .iter()
                .find(|f| f.ident == root)
                .map(|f| crate::type_classify::unboxed(&f.ty))
                .and_then(crate::type_classify::first_generic_type)
                .and_then(crate::type_classify::base_ident)
                .map(|id| id.to_string());
            match ty_name {
                Some(name) => quote! { Some(#name.into()) },
                None => quote! { None },
            }
        } else {
            quote! { None }
        };
        return quote! {
            naclac_lang::naclac_idl::idl_build_accounts::IdlSeedBuild::Account {
                path: #path.into(),
                account_type: #account_type_tokens,
            }
        };
    }
    splice_const_fallback(original_expr)
}

/// Builds `idl-build` tokens for one seed expression.
pub(super) fn build_idl_seed_expr(
    expr: &syn::Expr,
    account_names: &[String],
    instr_names: &[syn::Ident],
    parsed_fields: &[parser::ParsedField],
) -> proc_macro2::TokenStream {
    match expr {
        syn::Expr::Lit(expr_lit) => match &expr_lit.lit {
            syn::Lit::ByteStr(b) => literal_seed_tokens(&b.value()),
            syn::Lit::Str(s) => literal_seed_tokens(s.value().as_bytes()),
            syn::Lit::Int(int_lit) => {
                literal_seed_tokens(&naclac_syn::pda::int_literal_seed_byte(int_lit))
            }
            _ => splice_const_fallback(expr),
        },
        syn::Expr::Path(expr_path) => {
            let Some(segment) = expr_path.path.segments.last() else {
                return syn::Error::new_spanned(
                    expr_path,
                    "Naclac Error: a seed path must have at least one segment.",
                )
                .to_compile_error();
            };
            let ident = segment.ident.to_string();
            classify_named_seed(
                &ident,
                &ident,
                expr,
                account_names,
                instr_names,
                parsed_fields,
            )
        }
        syn::Expr::MethodCall(expr_method) => {
            if let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Int(int_lit),
                ..
            }) = &*expr_method.receiver
            {
                let method = expr_method.method.to_string();
                if method == "to_le_bytes" || method == "to_be_bytes" {
                    return literal_seed_tokens(&naclac_syn::pda::int_literal_seed_bytes(
                        int_lit,
                        method == "to_be_bytes",
                    ));
                }
            }
            if let Some(path) = naclac_syn::pda::extract_field_path(&expr_method.receiver) {
                let root = path
                    .split_once('.')
                    .map_or(path.as_str(), |(root, _)| root)
                    .to_string();
                classify_named_seed(
                    &path,
                    &root,
                    expr,
                    account_names,
                    instr_names,
                    parsed_fields,
                )
            } else {
                let root = naclac_syn::pda::extract_root_ident(&expr_method.receiver);
                classify_named_seed(
                    &root,
                    &root,
                    expr,
                    account_names,
                    instr_names,
                    parsed_fields,
                )
            }
        }
        syn::Expr::Field(expr_field) => {
            if let Some(path) = naclac_syn::pda::extract_field_path(expr) {
                let root = path
                    .split_once('.')
                    .map_or(path.as_str(), |(root, _)| root)
                    .to_string();
                classify_named_seed(
                    &path,
                    &root,
                    expr,
                    account_names,
                    instr_names,
                    parsed_fields,
                )
            } else {
                let field_name = quote::ToTokens::to_token_stream(&expr_field.member).to_string();
                let root = naclac_syn::pda::extract_root_ident(&expr_field.base);
                classify_named_seed(
                    &field_name,
                    &root,
                    expr,
                    account_names,
                    instr_names,
                    parsed_fields,
                )
            }
        }
        syn::Expr::Reference(expr_ref) => {
            build_idl_seed_expr(&expr_ref.expr, account_names, instr_names, parsed_fields)
        }
        syn::Expr::Array(expr_array) if expr_array.elems.len() == 1 => build_idl_seed_expr(
            &expr_array.elems[0],
            account_names,
            instr_names,
            parsed_fields,
        ),
        _ => splice_const_fallback(expr),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/accounts/idl_build/seeds.rs"]
mod tests;
