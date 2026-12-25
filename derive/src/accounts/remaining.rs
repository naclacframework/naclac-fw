//! The `Remaining<T>` field of an Accounts struct: finding it among the
//! fields, reading its `#[account(...)]`, and the code it adds to
//! `load_and_validate` and to the struct's lookup capacity.

use {
    super::Shared,
    crate::{
        accounts::field::{
            builtin_namespaces::{self, NAMESPACES, TOKEN_PROGRAM_KEY},
            checks::{
                args_tokens, constraint_check_tokens, decode_owner_literal, error_or,
                relational_field_index,
            },
            parser::{
                has_safety_doc_comment, is_reserved_key, parse_relation, parse_value_with_error,
                PluginConstraint, RelationConfig,
            },
        },
        type_classify,
    },
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
    syn::{punctuated::Punctuated, Expr, FieldsNamed, Ident, Type},
};

const KEY_ERROR: &str = "Naclac Error: a `Remaining` field accepts only `mut`, `signer`, \
                         `executable`, `rent_exempt`, `owner = X`, `slots = N`, relations, \
                         `token::*` and `mint::*` in `#[account(...)]`.";

/// The `Remaining<T>` field of a struct, which is not a declared account.
pub(super) struct RemainingField {
    pub(super) ident: Ident,
    pub(super) item_ty: Type,
    pub(super) mutable: bool,
    pub(super) signer: bool,
    pub(super) executable: bool,
    pub(super) rent_exempt: bool,
    pub(super) owner: Option<Expr>,
    pub(super) owner_error: Option<Expr>,
    pub(super) slots: Option<Expr>,
    pub(super) relations: Vec<RelationConfig>,
    pub(super) constraints: Vec<PluginConstraint>,
    pub(super) has_safety_doc: bool,
    #[cfg(feature = "idl-build")]
    pub(super) attrs: Vec<syn::Attribute>,
}

/// What a `Remaining` field's `#[account(...)]` says.
#[derive(Default)]
struct Attrs {
    mutable: bool,
    signer: bool,
    executable: bool,
    rent_exempt: bool,
    owner: Option<Expr>,
    owner_error: Option<Expr>,
    slots: Option<Expr>,
    relations: Vec<RelationConfig>,
    constraints: Vec<PluginConstraint>,
}

/// The `T` of a `Remaining<T>` type, or `None` for any other type.
fn item_type(ty: &Type) -> Option<&Type> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    if segment.ident != "Remaining" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    match args.args.first()? {
        syn::GenericArgument::Type(inner) if args.args.len() == 1 => Some(inner),
        _ => None,
    }
}

/// Splits the `Remaining<T>` field off `fields`: the struct without it, and its
/// parsed form. The field must be the last one, which also means there is one.
pub(super) fn split(fields: &FieldsNamed) -> syn::Result<(FieldsNamed, Option<RemainingField>)> {
    let count = fields.named.len();
    let mut found: Option<RemainingField> = None;
    let mut declared: Punctuated<syn::Field, syn::Token![,]> = Punctuated::new();
    for (position, field) in fields.named.iter().enumerate() {
        let Some(item_ty) = item_type(&field.ty) else {
            declared.push(field.clone());
            continue;
        };
        if position + 1 != count {
            return Err(syn::Error::new_spanned(
                &field.ty,
                "Naclac Error: a `Remaining` field must be the last field of the struct, and a \
                 struct can have only one.",
            ));
        }
        let attrs = parse_attrs(&field.attrs)?;
        if let Some(relation) = attrs.relations.first() {
            if type_classify::is_exactly(item_ty, "UncheckedAccount") {
                return Err(syn::Error::new_spanned(
                    &relation.field,
                    "Naclac Error: a relation reads each item's data, so it needs a typed list \
                     like `Remaining<Account<T>>`, not `Remaining<UncheckedAccount>`.",
                ));
            }
        }
        let Some(ident) = field.ident.clone() else {
            return Err(syn::Error::new_spanned(
                &field.ty,
                "Naclac Error: the `Remaining` field must be named.",
            ));
        };
        found = Some(RemainingField {
            ident,
            item_ty: item_ty.clone(),
            mutable: attrs.mutable,
            signer: attrs.signer,
            executable: attrs.executable,
            rent_exempt: attrs.rent_exempt,
            owner: attrs.owner,
            owner_error: attrs.owner_error,
            slots: attrs.slots,
            relations: attrs.relations,
            constraints: attrs.constraints,
            has_safety_doc: has_safety_doc_comment(&field.attrs),
            #[cfg(feature = "idl-build")]
            attrs: field.attrs.clone(),
        });
    }
    let mut declared_fields = fields.clone();
    declared_fields.named = declared;
    Ok((declared_fields, found))
}

/// The keys of the field's `#[account(...)]` attributes. Relations and the
/// `token::`/`mint::` keys are read as on a declared field, and a key written
/// twice is rejected as on a declared field.
fn parse_attrs(attrs: &[syn::Attribute]) -> syn::Result<Attrs> {
    let mut parsed = Attrs::default();
    let mut written_keys: Vec<String> = Vec::new();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("account")) {
        attr.parse_nested_meta(|meta| {
            let path = &meta.path;
            let written = path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect::<Vec<_>>()
                .join("::");
            if written_keys.contains(&written) {
                return Err(syn::Error::new_spanned(
                    path,
                    format!(
                        "Naclac Error: `{written}` is written more than once on this field; \
                         keep one."
                    ),
                ));
            }
            written_keys.push(written);
            if path.is_ident("mut") {
                parsed.mutable = true;
            } else if path.is_ident("signer") {
                parsed.signer = true;
            } else if path.is_ident("executable") {
                parsed.executable = true;
            } else if path.is_ident("rent_exempt") {
                parsed.rent_exempt = true;
            } else if path.is_ident("owner") {
                let (owner, error) = parse_value_with_error(&meta)?;
                parsed.owner = Some(owner);
                parsed.owner_error = error;
            } else if path.is_ident("slots") {
                parsed.slots = Some(meta.value()?.parse::<Expr>()?);
            } else if let Some(namespace) = item_namespace(path) {
                let mut namespace_path = path.clone();
                namespace_path.segments.pop();
                namespace_path.segments.pop_punct();
                let constraint = PluginConstraint {
                    namespace: namespace_path,
                    key: path.segments[1].ident.clone(),
                    value: meta.value()?.parse::<Expr>()?,
                };
                builtin_namespaces::validate_key(
                    namespace,
                    &constraint,
                    &parsed.constraints,
                    path,
                )?;
                parsed.constraints.push(constraint);
            } else if path.get_ident().is_some() && !is_reserved_key(path) {
                parsed.relations.push(parse_relation(path, &meta)?);
            } else {
                return Err(meta.error(KEY_ERROR));
            }
            Ok(())
        })?;
    }
    Ok(parsed)
}

/// The builtin namespace a `namespace::key` path is written in, when it is one
/// of `REMAINING_ITEM_NAMESPACES`.
fn item_namespace(path: &syn::Path) -> Option<&'static builtin_namespaces::Namespace> {
    if path.segments.len() != 2 {
        return None;
    }
    let name = path.segments[0].ident.to_string();
    if !builtin_namespaces::REMAINING_ITEM_NAMESPACES.contains(&name.as_str()) {
        return None;
    }
    builtin_namespaces::namespace(&name)
}

/// The compile error to emit, if any, and the `Option<Address>` the field's
/// `owner = ...` stands for. As on a declared field it names another field, a
/// base58 literal or any expression; a bad literal gives its error and no owner.
fn owner_tokens(shared: &Shared, owner: &Option<Expr>) -> (TokenStream, TokenStream) {
    let Some(owner) = owner else {
        return (quote! {}, quote! { None });
    };
    if let Some(index) = relational_field_index(owner, shared.fields) {
        return (
            quote! {},
            quote! { Some(naclac_lang::prelude::ToAddress::address(&accounts[#index])) },
        );
    }
    if let Expr::Lit(syn::ExprLit {
        lit: syn::Lit::Str(literal),
        ..
    }) = owner
    {
        return match decode_owner_literal(literal) {
            Ok(bytes) => (
                quote! {},
                quote! { Some(naclac_lang::prelude::Address::new_from_array([#(#bytes),*])) },
            ),
            Err(error) => (error, quote! { None }),
        };
    }
    (
        quote! {},
        quote! { Some(naclac_lang::prelude::ToAddress::address(&(#owner))) },
    )
}

/// The value of `LOOKUP_SLOTS`: how many account entries the instruction
/// accepts. Its declared accounts alone, unless it has a `Remaining` field.
pub(super) fn lookup_slots_expr(shared: &Shared) -> TokenStream {
    let declared = shared.fields.len();
    match shared.remaining {
        None => quote! { #declared },
        Some(RemainingField {
            slots: Some(slots), ..
        }) => quote! { naclac_lang::prelude::lookup_slots_with(#declared, #slots) },
        Some(_) => quote! { naclac_lang::prelude::default_lookup_slots(#declared) },
    }
}

/// The compile-time assertions on the `Remaining` field: the capacity fits one
/// instruction, a field of an unchecked type carries a `/// SAFETY:` doc, and
/// its items are not `Migration` accounts.
pub(super) fn guards(shared: &Shared) -> TokenStream {
    let struct_name = shared.struct_name;
    let capacity_msg =
        "Naclac Error: this Accounts struct's declared accounts plus `slots` exceed \
                        what one instruction can carry. Lower `slots` or split the struct.";
    let capacity = if shared.remaining.is_some() {
        quote! {
            const _: () = assert!(
                #struct_name::LOOKUP_SLOTS <= naclac_lang::prelude::MAX_ACCOUNT_ENTRIES,
                #capacity_msg
            );
        }
    } else {
        quote! {}
    };
    let safety = match shared.remaining {
        Some(remaining) if !remaining.has_safety_doc => {
            let item_ty = &remaining.item_ty;
            let msg = "Naclac Error: this field's type gets no automatic validation (like \
                       `UncheckedAccount`). Add a `/// SAFETY: ...` doc comment above the field \
                       explaining why that is safe.";
            quote! {
                const _: () = assert!(
                    !<#item_ty as naclac_lang::prelude::NaclacAccount>::UNCHECKED,
                    #msg
                );
            }
        }
        _ => quote! {},
    };
    let migration = match shared.remaining {
        Some(remaining) => {
            let item_ty = &remaining.item_ty;
            let msg = "Naclac Error: a `Remaining` list can't hold `Migration` accounts: it has \
                       no payer to resize them. Declare each one as its own field.";
            quote! {
                const _: () = assert!(
                    !<#item_ty as naclac_lang::prelude::NaclacAccount>::MIGRATES,
                    #msg
                );
            }
        }
        None => quote! {},
    };
    quote! {
        #capacity
        #safety
        #migration
    }
}

/// A reference to a constraint value inside the item check: the declared
/// account a field name stands for, else the expression as written.
fn item_value_reference(value: &Expr, shared: &Shared) -> TokenStream {
    match relational_field_index(value, shared.fields) {
        Some(index) => quote! { &__accounts[#index] },
        None => quote! { &(#value) },
    }
}

/// The field's `token::`/`mint::` checks on `__item`, in table order, built as
/// on a declared field: a written token program reaches every namespace that
/// takes one and is enough to run its check.
fn namespace_item_checks(shared: &Shared, field: &RemainingField) -> Vec<TokenStream> {
    let program_index =
        builtin_namespaces::written_token_program_index_in(&field.constraints, shared.fields);
    let mut checks = Vec::new();
    for namespace in NAMESPACES {
        let written = builtin_namespaces::written_in(&field.constraints, namespace);
        let program = if namespace.check.written_token_program {
            program_index.as_ref()
        } else {
            None
        };
        let triggered = program.is_some()
            || written
                .iter()
                .any(|(key, _)| namespace.check.trigger.iter().any(|t| *key == t));
        if !triggered {
            continue;
        }
        let program_member: Option<(Ident, Expr)> = match program {
            Some(Ok(index)) => Some((
                format_ident!("{}", TOKEN_PROGRAM_KEY),
                syn::parse_quote! { __accounts[#index] },
            )),
            Some(Err(error)) => {
                checks.push(error.clone());
                continue;
            }
            None => None,
        };
        let mut members = written;
        members.extend(program_member.iter().map(|(key, value)| (key, value)));
        let path = builtin_namespaces::path_tokens(namespace);
        let args = args_tokens(&path, &members, |value| item_value_reference(value, shared));
        let call = constraint_check_tokens(
            &path,
            &members,
            quote! { Check },
            quote! { __item },
            quote! { __slot },
            args,
        );
        checks.push(quote! { { #call } });
    }
    checks
}

/// The field's relations on `__item`, checked as on a declared field: the
/// item's named field must equal the target account's address.
fn relation_item_checks(shared: &Shared, field: &RemainingField) -> Vec<TokenStream> {
    let mut checks = Vec::new();
    for relation in &field.relations {
        let RelationConfig {
            field: name,
            target,
            custom_error,
        } = relation;
        let target_text = quote! { #target }.to_string();
        let Some(index) = relational_field_index(target, shared.fields) else {
            let error_msg = format!(
                "Naclac Error: relation target '{}' on '{}' is not a field of this \
                 struct.",
                target_text, field.ident
            );
            checks.push(quote! { core::compile_error!(#error_msg); });
            continue;
        };
        if shared.fields[index].is_optional {
            let error_msg = format!(
                "Naclac Error: relation target '{}' on '{}' is optional, so an absent \
                 target has no address. Make it required, or check the relation in the \
                 handler.",
                target_text, field.ident
            );
            checks.push(quote! { core::compile_error!(#error_msg); });
            continue;
        }
        let error = error_or(
            custom_error,
            quote! { naclac_lang::prelude::NaclacError::Unauthorized.err(__slot) },
        );
        checks.push(quote! {
            {
                let __val = __item.#name;
                let __target_key = naclac_lang::prelude::ToAddress::address(&__accounts[#index]);
                if __val != __target_key {
                    return Err(#error);
                }
            }
        });
    }
    checks
}

/// `Option<ItemCheck<T>>` running namespace checks then relations per item.
fn item_check(shared: &Shared, field: &RemainingField) -> TokenStream {
    let mut checks = namespace_item_checks(shared, field);
    checks.extend(relation_item_checks(shared, field));
    if checks.is_empty() {
        return quote! { None };
    }
    let item_ty = &field.item_ty;
    quote! {
        Some(
            (|__item: &#item_ty,
              __accounts: &[naclac_lang::prelude::AccountType],
              __slot: usize|
             -> naclac_lang::prelude::Result<()> {
                #(#checks)*
                Ok(())
            }) as naclac_lang::prelude::ItemCheck<#item_ty>,
        )
    }
}

/// Builds the `Remaining` field; `accounts` must index declared slots.
pub(super) fn build(shared: &Shared, remaining: &TokenStream) -> TokenStream {
    let Some(field) = shared.remaining else {
        return quote! {};
    };
    let RemainingField {
        ident,
        item_ty,
        mutable,
        signer,
        executable,
        rent_exempt,
        owner,
        owner_error,
        ..
    } = field;
    let declared = shared.fields.len();
    let (invalid_owner, owner) = owner_tokens(shared, owner);
    let owner_error = match owner_error {
        Some(error) => {
            quote! { Some((|| #error.into()) as fn() -> naclac_lang::prelude::ProgramError) }
        }
        None => quote! { None },
    };
    let check = item_check(shared, field);
    quote! {
        #invalid_owner
        let #ident = unsafe {
            naclac_lang::prelude::Remaining::<#item_ty>::new(
                program_id,
                &accounts[..#declared],
                #remaining,
                #declared,
                naclac_lang::prelude::RemainingRules {
                    signer: #signer,
                    mutable: #mutable,
                    executable: #executable,
                    rent_exempt: #rent_exempt,
                    owner: #owner,
                    owner_error: #owner_error,
                },
                #check,
                &__naclac_rent,
            )?
        };
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/remaining.rs"]
mod tests;
