//! Parses the `#[account(...)]` attribute of each field of an Accounts struct
//! into a `ParsedField` for the code generators. `attrs` reads the attribute
//! text, `validate` rejects invalid combinations and fills defaults.

mod attrs;
mod validate;

pub(crate) use attrs::{is_reserved_key, parse_relation};
pub(crate) use validate::has_safety_doc_comment;

use syn::{FieldsNamed, Ident, Type};

/// A field's `bump = ...` constraint: either bare `bump` (auto-derive/
/// auto-verify the canonical bump) or an explicit `bump = <expr>`, which a
/// field that creates its account (`init`, `init_if_needed`, `init_unchecked`)
/// cannot use.
pub enum PdaBump {
    Auto,
    Explicit(syn::Expr),
}

/// A field's `seeds = ...` constraint: the seed list written out, or a call
/// of the `seeds` function an `#[account]` with `#[seeds(..)]` generates, as
/// in `seeds = PoolState::seeds(token_a_mint, token_b_mint, id)`.
#[derive(Clone)]
pub enum PdaSeeds {
    List(syn::ExprArray),
    Typed(syn::ExprCall),
}

impl PdaSeeds {
    /// The expressions the seeds are computed from: the elements of a list,
    /// or the arguments of a typed call.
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

pub struct ParsedField {
    pub ident: Ident,
    pub ty: Type,
    pub is_signer: bool,
    pub is_mut: bool,
    pub is_alias: bool,
    /// `dup`: this read-only field may repeat an earlier account of the
    /// instruction, unless that account is in a `mut` slot not marked
    /// `unsafe(alias)`. Any other field that repeats an earlier account is
    /// rejected at runtime.
    pub is_dup: bool,
    pub is_executable: bool,
    pub is_rent_exempt: bool,
    pub pda_program: Option<syn::Expr>,
    pub pda_seed: Option<PdaSeeds>,
    pub pda_bump: Option<PdaBump>,
    pub init_config: Option<InitConfig>,
    pub is_init_if_needed: bool,
    /// `init_unchecked`: creates the account like `init` but through naclac-core's
    /// unchecked `CreateAccount` CPI, with no prefund-awareness (it fails with
    /// `AccountAlreadyInUse` if the target already holds lamports) and, on
    /// pinocchio, no runtime `is_borrowed()` aliasing check. Mutually exclusive
    /// with `init`/`init_if_needed`, and rejected on `associated_token::mint`,
    /// `mint::decimals` and `token::mint` fields, whose creation does not go
    /// through those helpers.
    pub is_init_unchecked: bool,
    pub close_destination: Option<Ident>,
    pub relations: Vec<RelationConfig>,
    pub owner: Option<syn::Expr>,
    pub address: Option<syn::Expr>,
    /// True when `address = ..` was written on the field; false when `address`
    /// is the program id implied by a `Program<T>` type, or the rent sysvar.
    pub address_written: bool,
    pub realloc: Option<ReallocConfig>,
    /// `extra_accounts = [...]` on an `init`/`init_if_needed` associated-token
    /// field: other fields (by name) appended to the generated ATA-creation CPI's
    /// account list. Needed when a raw lamport mutation touched the `payer`
    /// right before the `init`, as the runtime only reconciles such a write for
    /// accounts present in the next CPI (see
    /// `naclac_token::associated_token::create_idempotent_with_extra_accounts_signed`).
    pub extra_accounts: Option<syn::ExprArray>,
    /// `namespace::key = value` constraints, builtin (`builtin_namespaces`)
    /// or provided by another crate (see `naclac_core::constraint`), in the
    /// order written.
    pub plugin_constraints: Vec<PluginConstraint>,
    pub index: usize,
    /// True if the field was declared `Option<T>`. `ty` is always the inner
    /// `T`, so code reading `ty` needs no `Option`-awareness; the loader gates
    /// this field behind a sentinel check instead.
    pub is_optional: bool,
    /// True if a doc comment line of the field starts with `SAFETY:`.
    pub has_safety_doc: bool,
    /// Set when this field's own `#[account(...)]` failed to parse. The field
    /// still gets a `ParsedField` (constraint data at safe defaults) so one
    /// field's mistake does not abort the whole struct; the codegen sites that
    /// would use its constraint data emit this error in its place.
    pub parse_error: Option<syn::Error>,
}

/// One `namespace::key = value` constraint. `namespace` is the path as
/// written (everything before the last segment); the crate it names must
/// export `Args`, `Constraint` and `RULES`.
#[derive(Clone)]
pub struct PluginConstraint {
    pub namespace: syn::Path,
    pub key: Ident,
    pub value: syn::Expr,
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

/// Either a caller-supplied size expression (`realloc = <expr>`) or a list
/// of `#[account]` types the field's discriminator is matched against
/// (`realloc::any_of = [Type1, Type2, ...]`), sized to whichever type's
/// `DISCRIMINATOR` the account's raw data actually starts with.
pub enum ReallocSpace {
    Expr(syn::Expr),
    AnyOf(Vec<syn::Type>),
}

pub struct ReallocConfig {
    pub space: ReallocSpace,
    pub payer: Ident,
    /// `realloc::grow_only`, accepted only on `any_of` fields: clamps
    /// the computed size to never go below the account's current length, so
    /// `any_of` can never shrink an account. See `realloc::generate_any_of_space_expr`.
    pub grow_only: bool,
}

/// Parses the named fields of an `Accounts` struct.
///
/// Iterates over all fields and their attached `#[account(...)]` attributes to extract
/// and configure security checks, PDA seeds, initialization parameters, and program constraints.
/// A single field whose `#[account(...)]` fails to parse does not abort parsing for the
/// rest of the struct — see `parse_one_field`'s doc and `ParsedField::parse_error`.
pub fn parse_struct_fields(fields: &FieldsNamed) -> syn::Result<Vec<ParsedField>> {
    let mut parsed_fields = Vec::new();

    for (idx, field) in fields.named.iter().enumerate() {
        let parsed = match parse_one_field(idx, field) {
            Ok(parsed) => parsed,
            Err(err) => {
                // `ty` and `is_optional` come from the type alone, so the
                // loader code, which always reads them, still compiles for a
                // field whose attribute failed to parse.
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
                    address: None,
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

    // `close = dest` and `realloc::payer` write a second field (the
    // destination or payer) as well as the annotated one. Both ends are forced
    // `is_mut` so the writable check and the duplicate-mutable protection
    // cover every account these constraints write.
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

    // A field's mutability is only final here, after the forcing above.
    for field in &mut parsed_fields {
        if field.parse_error.is_some() {
            continue;
        }
        if field.is_dup && field.is_mut {
            field.parse_error = Some(syn::Error::new_spanned(
                &field.ident,
                "Naclac Error: a `dup` field is read-only, but `close` or `realloc::payer` writes \
                 this one. Use `unsafe(alias)` for a mutable duplicate.",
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

/// Parses a single field's `#[account(...)]` attribute. `parse_struct_fields`
/// substitutes a safe-defaults `ParsedField` carrying the error in
/// `parse_error` for any field this returns `Err` for, so one field's mistake
/// does not discard the other fields' parsed data.
fn parse_one_field(idx: usize, field: &syn::Field) -> syn::Result<ParsedField> {
    let Some(ident) = field.ident.clone() else {
        return Err(syn::Error::new_spanned(
            field,
            "Naclac Error: Accounts struct fields must be named.",
        ));
    };
    // `Option<>` is unwrapped once, so every later check reads `ty` as the
    // inner type.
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
