//! The `Remaining<T>` field of an Accounts struct: finding it among the
//! fields, reading its `#[account(mut, slots = N)]`, and the code it adds to
//! `load_and_validate` and to the struct's lookup capacity.

use {
    super::Shared,
    crate::accounts::field::parser::has_safety_doc_comment,
    proc_macro2::TokenStream,
    quote::quote,
    syn::{punctuated::Punctuated, Expr, FieldsNamed, Ident, Type},
};

/// The `Remaining<T>` field of a struct, which is not a declared account.
pub(super) struct RemainingField {
    pub(super) ident: Ident,
    pub(super) item_ty: Type,
    pub(super) mutable: bool,
    pub(super) slots: Option<Expr>,
    pub(super) has_safety_doc: bool,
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
        let (mutable, slots) = parse_attrs(&field.attrs)?;
        let Some(ident) = field.ident.clone() else {
            return Err(syn::Error::new_spanned(
                &field.ty,
                "Naclac Error: the `Remaining` field must be named.",
            ));
        };
        found = Some(RemainingField {
            ident,
            item_ty: item_ty.clone(),
            mutable,
            slots,
            has_safety_doc: has_safety_doc_comment(&field.attrs),
        });
    }
    let mut declared_fields = fields.clone();
    declared_fields.named = declared;
    Ok((declared_fields, found))
}

/// `(mut, slots)` from the field's `#[account(...)]` attributes.
fn parse_attrs(attrs: &[syn::Attribute]) -> syn::Result<(bool, Option<Expr>)> {
    let mut mutable = false;
    let mut slots = None;
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("account")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("mut") {
                mutable = true;
                return Ok(());
            }
            if meta.path.is_ident("slots") {
                slots = Some(meta.value()?.parse::<Expr>()?);
                return Ok(());
            }
            Err(meta.error(
                "Naclac Error: a `Remaining` field accepts only `mut` and `slots = N` in \
                 `#[account(...)]`.",
            ))
        })?;
    }
    Ok((mutable, slots))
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
        ..
    } = field;
    let declared = shared.fields.len();
    quote! {
        let #ident = unsafe {
            naclac_lang::prelude::Remaining::<#item_ty>::new(
                program_id,
                #remaining,
                #declared,
                #mutable,
            )?
        };
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/remaining.rs"]
mod tests;
