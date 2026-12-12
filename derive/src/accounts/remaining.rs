//! The `Remaining<T>` field of an Accounts struct: finding it among the
//! fields, reading its `#[account(...)]`, and the code it adds to
//! `load_and_validate` and to the struct's lookup capacity.

use {
    super::Shared,
    crate::accounts::field::{
        checks::{decode_owner_literal, relational_field_index},
        parser::has_safety_doc_comment,
    },
    proc_macro2::TokenStream,
    quote::quote,
    syn::{punctuated::Punctuated, Expr, FieldsNamed, Ident, Type},
};

/// The `Remaining<T>` field of a struct, which is not a declared account.
pub(super) struct RemainingField {
    pub(super) ident: Ident,
    pub(super) item_ty: Type,
    pub(super) mutable: bool,
    pub(super) signer: bool,
    pub(super) executable: bool,
    pub(super) rent_exempt: bool,
    pub(super) owner: Option<Expr>,
    pub(super) slots: Option<Expr>,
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
    slots: Option<Expr>,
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
            slots: attrs.slots,
            has_safety_doc: has_safety_doc_comment(&field.attrs),
            #[cfg(feature = "idl-build")]
            attrs: field.attrs.clone(),
        });
    }
    let mut declared_fields = fields.clone();
    declared_fields.named = declared;
    Ok((declared_fields, found))
}

/// The keys of the field's `#[account(...)]` attributes.
fn parse_attrs(attrs: &[syn::Attribute]) -> syn::Result<Attrs> {
    let mut parsed = Attrs::default();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("account")) {
        attr.parse_nested_meta(|meta| {
            let path = &meta.path;
            if path.is_ident("mut") {
                parsed.mutable = true;
            } else if path.is_ident("signer") {
                parsed.signer = true;
            } else if path.is_ident("executable") {
                parsed.executable = true;
            } else if path.is_ident("rent_exempt") {
                parsed.rent_exempt = true;
            } else if path.is_ident("owner") {
                parsed.owner = Some(meta.value()?.parse::<Expr>()?);
            } else if path.is_ident("slots") {
                parsed.slots = Some(meta.value()?.parse::<Expr>()?);
            } else {
                return Err(meta.error(
                    "Naclac Error: a `Remaining` field accepts only `mut`, `signer`, \
                     `executable`, `rent_exempt`, `owner = X` and `slots = N` in \
                     `#[account(...)]`.",
                ));
            }
            Ok(())
        })?;
    }
    Ok(parsed)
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
/// instruction, and a field of an unchecked type carries a `/// SAFETY:` doc.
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
    quote! {
        #capacity
        #safety
    }
}

/// The statement that builds the `Remaining` field from `remaining` (the
/// accounts after the declared ones), or nothing for a struct without one.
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
        ..
    } = field;
    let declared = shared.fields.len();
    let (owner_error, owner) = owner_tokens(shared, owner);
    quote! {
        #owner_error
        let #ident = unsafe {
            naclac_lang::prelude::Remaining::<#item_ty>::new(
                program_id,
                #remaining,
                #declared,
                naclac_lang::prelude::RemainingRules {
                    signer: #signer,
                    mutable: #mutable,
                    executable: #executable,
                    rent_exempt: #rent_exempt,
                },
                #owner,
                &__naclac_rent,
            )?
        };
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/remaining.rs"]
mod tests;
