//! Parses the `#[account(...)]` attribute of each field of an Accounts struct
//! into a `ParsedField` for the code generators. `keys` reads the attribute
//! text, `attrs` sorts its keys, `validate` rejects invalid combinations and
//! fills defaults.

mod attrs;
mod keys;
mod validate;

pub(crate) use {
    attrs::{is_reserved_key, relation},
    keys::{no_keys, no_own_error, not_a_key, read_keys, Key},
    validate::has_safety_doc_comment,
};

use {
    super::builtin_namespaces,
    proc_macro2::TokenStream,
    quote::quote,
    syn::{FieldsNamed, Ident, Type},
};

/// Bare `bump` (canonical) or explicit `bump = <expr>` (disallowed with `init`).
pub enum PdaBump {
    Auto,
    Explicit(syn::Expr),
}

/// Seed list `[..]` or typed `Account::seeds(..)` call.
#[derive(Clone)]
pub enum PdaSeeds {
    List(syn::ExprArray),
    Typed(syn::ExprCall),
}

impl PdaSeeds {
    pub fn exprs(&self) -> Vec<&syn::Expr> {
        match self {
            PdaSeeds::List(array) => array.elems.iter().collect(),
            PdaSeeds::Typed(call) => call.args.iter().collect(),
        }
    }

    pub fn span(&self) -> proc_macro2::Span {
        match self {
            PdaSeeds::List(array) => syn::spanned::Spanned::span(array),
            PdaSeeds::Typed(call) => syn::spanned::Spanned::span(call),
        }
    }
}

/// A `#[account(group)]` field: its name and the Accounts struct it holds.
#[derive(Clone)]
pub struct FieldGroup {
    pub ident: Ident,
    pub path: syn::Path,
}

pub struct ParsedField {
    pub ident: Ident,
    /// The group this account belongs to, or `None` for a field of the struct itself.
    pub group: Option<FieldGroup>,
    pub ty: Type,
    pub is_signer: bool,
    pub is_mut: bool,
    pub is_alias: bool,
    /// Read-only field allowed to repeat an earlier non-`mut` (or `unsafe(alias)`) account.
    pub is_dup: bool,
    pub is_executable: bool,
    pub is_rent_exempt: bool,
    pub pda_program: Option<syn::Expr>,
    pub pda_seed: Option<PdaSeeds>,
    pub pda_bump: Option<PdaBump>,
    pub init_config: Option<InitConfig>,
    pub is_init_if_needed: bool,
    /// Creates via unchecked `CreateAccount` CPI (no prefund handling or pinocchio alias check).
    pub is_init_unchecked: bool,
    pub close_destination: Option<Ident>,
    pub relations: Vec<RelationConfig>,
    pub owner: Option<syn::Expr>,
    /// The `Error` of `owner = .. @ Error`.
    pub owner_error: Option<syn::Expr>,
    pub address: Option<syn::Expr>,
    /// The `Error` of `address = .. @ Error`.
    pub address_error: Option<syn::Expr>,
    /// True for explicit `address = ..`; false for implied `Program<T>`/`Rent` addresses.
    pub address_written: bool,
    pub realloc: Option<ReallocConfig>,
    /// Extra accounts appended to an `init_if_needed` ATA-creation CPI.
    pub extra_accounts: Option<syn::ExprArray>,
    /// The constraints of a namespace (builtin or external), in written order.
    pub plugin_constraints: Vec<PluginConstraint>,
    pub index: usize,
    /// True for `Option<T>`; `ty` already holds the unwrapped inner `T`.
    pub is_optional: bool,
    pub has_safety_doc: bool,
    /// Deferred field parse error so sibling fields still parse.
    pub parse_error: Option<syn::Error>,
}

impl ParsedField {
    /// The path of this account inside the loaded struct: `mint`, or `transfer.mint` in a group.
    pub fn access(&self) -> TokenStream {
        let ident = &self.ident;
        match &self.group {
            Some(FieldGroup { ident: group, .. }) => quote! { #group.#ident },
            None => quote! { #ident },
        }
    }
}

/// The path inside the loaded struct of the account an expression starts with, followed by the
/// rest of the expression. An expression that starts with no account is returned as written.
pub fn access_of(expr: &impl quote::ToTokens, fields: &[ParsedField]) -> TokenStream {
    let tokens = quote! { #expr };
    let group = match tokens.clone().into_iter().next() {
        Some(proc_macro2::TokenTree::Ident(first)) => fields
            .iter()
            .find(|field| field.ident == first)
            .and_then(|field| field.group.as_ref()),
        _ => None,
    };
    match group {
        Some(FieldGroup { ident, .. }) => quote! { #ident.#tokens },
        None => tokens,
    }
}

/// One key of a namespace, such as `mint` of `token`, with its value.
#[derive(Clone)]
pub struct PluginConstraint {
    pub namespace: syn::Path,
    pub key: Ident,
    pub value: syn::Expr,
    /// The `Error` of `key = .. @ Error`.
    pub error: Option<syn::Expr>,
}

#[derive(Clone)]
pub struct RelationConfig {
    pub field: Ident,
    pub target: syn::Expr,
    pub custom_error: Option<syn::Expr>,
}

pub struct InitConfig {
    pub payer: syn::Expr,
    pub space: Option<syn::Expr>,
}

pub enum ReallocSpace {
    Expr(syn::Expr),
    AnyOf(Vec<syn::Type>),
}

pub struct ReallocConfig {
    pub space: ReallocSpace,
    pub payer: Ident,
    /// Clamps the size `any_of` gives so it never shrinks the account.
    pub grow_only: bool,
}

/// Parses all fields of an `Accounts` struct, recording per-field errors in
/// `ParsedField::parse_error` so sibling fields continue parsing.
pub fn parse_struct_fields(fields: &FieldsNamed) -> syn::Result<Vec<ParsedField>> {
    let mut parsed_fields = Vec::new();

    for (idx, field) in fields.named.iter().enumerate() {
        let parsed = match parse_one_field(idx, field) {
            Ok(parsed) => parsed,
            Err(err) => {
                let is_optional = crate::type_classify::is_option_account(&field.ty);
                let ty = crate::type_classify::option_inner_type(&field.ty)
                    .cloned()
                    .unwrap_or_else(|| field.ty.clone());
                let Some(ident) = field.ident.clone() else {
                    return Err(syn::Error::new_spanned(
                        field,
                        "Naclac Error: Accounts struct fields must be named.",
                    ));
                };
                ParsedField {
                    ident,
                    group: None,
                    ty,
                    is_optional,
                    is_signer: false,
                    is_mut: false,
                    is_alias: false,
                    is_dup: false,
                    is_executable: false,
                    is_rent_exempt: false,
                    pda_program: None,
                    pda_seed: None,
                    pda_bump: None,
                    init_config: None,
                    is_init_if_needed: false,
                    is_init_unchecked: false,
                    close_destination: None,
                    relations: Vec::new(),
                    owner: None,
                    owner_error: None,
                    address: None,
                    address_error: None,
                    address_written: false,
                    realloc: None,
                    extra_accounts: None,
                    plugin_constraints: Vec::new(),
                    index: idx,
                    has_safety_doc: validate::has_safety_doc_comment(&field.attrs),
                    parse_error: Some(err),
                }
            }
        };
        parsed_fields.push(parsed);
    }

    // Force both endpoints of `close` and a `realloc` payer mutable before checking `dup`/`alias`.
    let mut extra_mut_targets: Vec<Ident> = Vec::new();
    for field in &parsed_fields {
        if let Some(dest) = &field.close_destination {
            extra_mut_targets.push(dest.clone());
        }
        if let Some(realloc_config) = &field.realloc {
            extra_mut_targets.push(realloc_config.payer.clone());
        }
    }
    for field in &mut parsed_fields {
        if field.close_destination.is_some() || field.realloc.is_some() {
            field.is_mut = true;
        }
        if extra_mut_targets.contains(&field.ident) {
            field.is_mut = true;
        }
    }

    let optional_fields: Vec<Ident> = parsed_fields
        .iter()
        .filter(|field| field.is_optional)
        .map(|field| field.ident.clone())
        .collect();
    for field in &mut parsed_fields {
        if field.parse_error.is_some() {
            continue;
        }
        let close = field.close_destination.as_ref().map(|to| ("`close`", to));
        let realloc_payer = field
            .realloc
            .as_ref()
            .map(|realloc| ("`payer` of `realloc`", &realloc.payer));
        let init_payer = field
            .init_config
            .as_ref()
            .and_then(|init| match &init.payer {
                syn::Expr::Path(path) => path.path.get_ident(),
                _ => None,
            })
            .map(|payer| ("`payer`", payer));
        let address = match &field.address {
            Some(syn::Expr::Path(path)) => path.path.get_ident(),
            _ => None,
        }
        .map(|address| ("`address`", address));
        let constraint_values = builtin_namespaces::named_fields(&field.plugin_constraints);
        let optional = [close, realloc_payer, init_payer, address]
            .into_iter()
            .flatten()
            .chain(
                constraint_values
                    .iter()
                    .map(|(key, named)| (key.as_str(), *named)),
            )
            .find(|(_, named)| optional_fields.contains(named));
        if let Some((key, named)) = optional {
            field.parse_error = Some(optional_account_error(key, named));
            continue;
        }
        if field.is_dup && field.is_mut {
            field.parse_error = Some(syn::Error::new_spanned(
                &field.ident,
                "Naclac Error: a `dup` field is read-only, but `close` or the `payer` of `realloc` \
                 writes this one. Use `unsafe(alias)` for a mutable duplicate.",
            ));
        }
        if field.is_alias && !field.is_mut {
            field.parse_error = Some(syn::Error::new_spanned(
                &field.ident,
                "Naclac Error: `unsafe(alias)` is for `mut` fields. Use `dup` on a read-only \
                 field that may repeat another account.",
            ));
        }
    }

    Ok(parsed_fields)
}

/// The error for a `key` whose value is `named`, an account that may be absent: the address in its
/// slot is then this program's own id.
pub(crate) fn optional_account_error(key: &str, named: &Ident) -> syn::Error {
    syn::Error::new_spanned(
        named,
        format!(
            "Naclac Error: {key} names an optional account, which may be absent. Make `{named}` a \
             required account."
        ),
    )
}

fn parse_one_field(idx: usize, field: &syn::Field) -> syn::Result<ParsedField> {
    let Some(ident) = field.ident.clone() else {
        return Err(syn::Error::new_spanned(
            field,
            "Naclac Error: Accounts struct fields must be named.",
        ));
    };
    let is_optional = crate::type_classify::is_option_account(&field.ty);
    let ty = crate::type_classify::option_inner_type(&field.ty)
        .cloned()
        .unwrap_or_else(|| field.ty.clone());

    let raw = attrs::RawAttrs::parse(&field.attrs)?;
    validate::finish(raw, idx, ident, ty, is_optional, &field.attrs)
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/parser/mod.rs"]
mod tests;
