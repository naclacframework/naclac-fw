//! AST-based type classification shared across macros. Matches `Type::Path`
//! segments (never stringified types) only to pick code shapes and
//! diagnostics; sizes and layouts come from compiler-resolved traits.

use syn::{GenericArgument, PathArguments, Type};

/// Last path segment ident after unwrapping `Box<...>`, or `None` for non-path types.
pub(crate) fn base_ident(ty: &Type) -> Option<syn::Ident> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    if segment.ident == "Box" {
        if let PathArguments::AngleBracketed(args) = &segment.arguments {
            for arg in &args.args {
                if let GenericArgument::Type(inner) = arg {
                    return base_ident(inner);
                }
            }
        }
    }
    Some(segment.ident.clone())
}

/// True if `ty`'s base ident (after `Box<...>` unwrapping) is exactly `name`.
pub(crate) fn is_exactly(ty: &Type, name: &str) -> bool {
    base_ident(ty).is_some_and(|id| id == name)
}

/// The `T` of an `Account<T>`, looking through any `Box<...>` layers. `None`
/// for every other type, including `InterfaceAccount<T>`, whose `T` does not
/// name one concrete account layout.
pub(crate) fn account_inner_type(ty: &Type) -> Option<&Type> {
    let mut current = ty;
    while is_box(current) {
        current = first_generic_type(current)?;
    }
    if is_exactly(current, "Account") {
        first_generic_type(current)
    } else {
        None
    }
}

/// The `Old` and `New` of a `Migration<Old, New>`, looking through any `Box<...>` layers.
pub(crate) fn migration_types(ty: &Type) -> Option<(&Type, &Type)> {
    let Type::Path(type_path) = unboxed(ty) else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    let mut types = args.args.iter().filter_map(|arg| match arg {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    });
    if segment.ident != "Migration" {
        return None;
    }
    Some((types.next()?, types.next()?))
}

fn is_box(ty: &Type) -> bool {
    matches!(ty, Type::Path(p) if p.path.segments.last().is_some_and(|s| s.ident == "Box"))
}

/// `ty` without its `Box<..>` layers.
pub(crate) fn unboxed(ty: &Type) -> &Type {
    let mut current = ty;
    while is_box(current) {
        match first_generic_type(current) {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

/// First generic type argument of `ty`'s last segment without unwrapping `Box`.
pub(crate) fn first_generic_type(ty: &Type) -> Option<&Type> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    args.args.iter().find_map(|a| match a {
        GenericArgument::Type(t) => Some(t),
        _ => None,
    })
}

/// True if `ty`'s first generic argument has base ident `name`.
pub(crate) fn inner_is(ty: &Type, name: &str) -> bool {
    first_generic_type(ty).is_some_and(|inner| is_exactly(inner, name))
}

/// True if `ty`'s outermost segment is `Option`. Does not unwrap
/// `Box<Option<T>>`, while `Option<Box<T>>` matches as optional.
pub(crate) fn is_option_account(ty: &Type) -> bool {
    let Type::Path(type_path) = ty else {
        return false;
    };
    type_path
        .path
        .segments
        .last()
        .is_some_and(|s| s.ident == "Option")
}

/// Returns `T` when `ty`'s outermost segment is `Option<T>`.
pub(crate) fn option_inner_type(ty: &Type) -> Option<&Type> {
    if is_option_account(ty) {
        first_generic_type(ty)
    } else {
        None
    }
}

/// An error when `ident` is a name that naclac's IDL and generated clients
/// give to a framework type, so a user type with it would be read as that type.
pub(crate) fn reserved_type_name_error(ident: &syn::Ident) -> Option<syn::Error> {
    (ident == "Bool").then(|| {
        syn::Error::new_spanned(
            ident,
            "Naclac Error: `Bool` is reserved (naclac's one-byte boolean and the IDL's `bool`); \
             rename this type.",
        )
    })
}

/// True if `ty` is `Pubkey`, which Solana v3 replaced with `Address`.
pub(crate) fn is_deprecated_pubkey(ty: &Type) -> bool {
    is_exactly(ty, "Pubkey")
}

/// True for an integer, a float, a `bool`, an `Address`, or an array of these: a type whose
/// Borsh encoding is never longer than the type is in memory.
pub(crate) fn is_fixed_size_scalar(ty: &Type) -> bool {
    const SCALARS: [&str; 16] = [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        "f32", "f64", "bool", "Address",
    ];
    match ty {
        Type::Array(array) => is_fixed_size_scalar(&array.elem),
        Type::Group(group) => is_fixed_size_scalar(&group.elem),
        Type::Paren(paren) => is_fixed_size_scalar(&paren.elem),
        _ => SCALARS.iter().any(|name| is_exactly(ty, name)),
    }
}

/// True if `ty` is `&[u8]`.
pub(crate) fn is_byte_slice_ref(ty: &Type) -> bool {
    if let Type::Reference(r) = ty {
        if let Type::Slice(slice) = &*r.elem {
            return is_exactly(&slice.elem, "u8");
        }
    }
    false
}

/// Classifies collection/option types for codegen routing.
pub(crate) enum DynamicKind {
    ZcVec,
    ZcString,
    HeapVec,
    HeapString,
    /// Fixed wire size via `NaclacPod`, but not raw `Pod`: a struct containing
    /// `Option<T>` cannot be byte-cast as a whole.
    OptionPod,
    Fixed,
}

pub(crate) fn classify_dynamic(ty: &Type) -> DynamicKind {
    match base_ident(ty)
        .as_ref()
        .map(syn::Ident::to_string)
        .as_deref()
    {
        Some("ZcVec") => DynamicKind::ZcVec,
        Some("ZcString") => DynamicKind::ZcString,
        Some("Vec") => DynamicKind::HeapVec,
        Some("String") => DynamicKind::HeapString,
        Some("Option") => DynamicKind::OptionPod,
        _ => DynamicKind::Fixed,
    }
}

/// Prelude path for `ZcVec`/`ZcString` with lifetimes stripped and cap args kept.
pub(crate) fn zc_view_type(ty: &Type) -> Option<proc_macro2::TokenStream> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    if segment.ident != "ZcVec" && segment.ident != "ZcString" {
        return None;
    }
    let ident = &segment.ident;
    let arguments: Vec<&GenericArgument> = match &segment.arguments {
        PathArguments::AngleBracketed(args) => args
            .args
            .iter()
            .filter(|argument| !matches!(argument, GenericArgument::Lifetime(_)))
            .collect(),
        _ => Vec::new(),
    };
    Some(if arguments.is_empty() {
        quote::quote! { naclac_lang::prelude::#ident }
    } else {
        quote::quote! { naclac_lang::prelude::#ident<#(#arguments),*> }
    })
}

/// Rejects `ZcVec<T>`/`ZcString` fields in types that must own their bytes.
pub(crate) fn zc_view_field_error<'a>(
    fields: impl Iterator<Item = &'a syn::Field>,
    owner: &str,
    advice: &str,
) -> Option<syn::Error> {
    let mut combined: Option<syn::Error> = None;
    for field in fields {
        let view = match classify_dynamic(&field.ty) {
            DynamicKind::ZcVec => "ZcVec<T>",
            DynamicKind::ZcString => "ZcString",
            _ => continue,
        };
        let error = syn::Error::new_spanned(
            &field.ty,
            format!(
                "Naclac Error: '{view}' can't be a field of {owner}: it is a view into the \
                 instruction data and owns no bytes. {advice}"
            ),
        );
        match &mut combined {
            Some(existing) => existing.combine(error),
            None => combined = Some(error),
        }
    }
    combined
}

/// True if `ty` is, or contains anywhere in its generic arguments, arrays or
/// references, a `FixedVec<T, N>` or `FixedString<N>`.
fn contains_fixed_capacity(ty: &Type) -> bool {
    match ty {
        Type::Path(type_path) => type_path.path.segments.iter().any(|segment| {
            segment.ident == "FixedVec"
                || segment.ident == "FixedString"
                || matches!(
                    &segment.arguments,
                    PathArguments::AngleBracketed(args) if args.args.iter().any(|arg| {
                        matches!(arg, GenericArgument::Type(inner) if contains_fixed_capacity(inner))
                    })
                )
        }),
        Type::Array(array) => contains_fixed_capacity(&array.elem),
        Type::Reference(reference) => contains_fixed_capacity(&reference.elem),
        Type::Slice(slice) => contains_fixed_capacity(&slice.elem),
        _ => false,
    }
}

/// Rejects `FixedVec`/`FixedString` where clients lack capacity metadata.
pub(crate) fn fixed_capacity_field_error<'a>(
    fields: impl Iterator<Item = &'a syn::Field>,
    owner: &str,
    advice: &str,
) -> Option<syn::Error> {
    let mut combined: Option<syn::Error> = None;
    for field in fields {
        if !contains_fixed_capacity(&field.ty) {
            continue;
        }
        let error = syn::Error::new_spanned(
            &field.ty,
            format!(
                "Naclac Error: 'FixedVec'/'FixedString' can't be a field of {owner}: clients \
                 only know capacity for accounts, events, structs and arguments. {advice}"
            ),
        );
        match &mut combined {
            Some(existing) => existing.combine(error),
            None => combined = Some(error),
        }
    }
    combined
}

/// Adds or reuses a lifetime parameter on `input` for direct `ZcVec`/`ZcString`
/// fields; returns `None` without modifying `input` if none are present.
pub(crate) fn thread_view_lifetime(input: &mut syn::DeriveInput) -> Option<syn::Lifetime> {
    let syn::Data::Struct(data) = &mut input.data else {
        return None;
    };
    let syn::Fields::Named(fields) = &mut data.fields else {
        return None;
    };
    let is_view = |ty: &Type| {
        matches!(
            classify_dynamic(ty),
            DynamicKind::ZcVec | DynamicKind::ZcString
        )
    };
    if !fields.named.iter().any(|f| is_view(&f.ty)) {
        return None;
    }

    let lifetime = match input.generics.lifetimes().next() {
        Some(param) => param.lifetime.clone(),
        None => {
            let lifetime = syn::Lifetime::new("'a", proc_macro2::Span::call_site());
            input.generics.params.insert(
                0,
                syn::GenericParam::Lifetime(syn::LifetimeParam::new(lifetime.clone())),
            );
            lifetime
        }
    };

    for field in fields.named.iter_mut() {
        let Type::Path(type_path) = &mut field.ty else {
            continue;
        };
        let Some(segment) = type_path.path.segments.last_mut() else {
            continue;
        };
        let is_string = segment.ident == "ZcString";
        if !is_string && segment.ident != "ZcVec" {
            continue;
        }
        if matches!(segment.arguments, PathArguments::None) {
            if is_string {
                segment.arguments = PathArguments::AngleBracketed(syn::parse_quote!(<#lifetime>));
            }
            continue;
        }
        if let PathArguments::AngleBracketed(args) = &mut segment.arguments {
            if !args
                .args
                .iter()
                .any(|a| matches!(a, GenericArgument::Lifetime(_)))
            {
                args.args
                    .insert(0, GenericArgument::Lifetime(lifetime.clone()));
            }
        }
    }
    Some(lifetime)
}

/// True if `ty` is `Account<T>` or `InterfaceAccount<T>`.
pub(crate) fn is_account_wrapper(ty: &Type) -> bool {
    matches!(
        base_ident(ty)
            .as_ref()
            .map(syn::Ident::to_string)
            .as_deref(),
        Some("Account") | Some("InterfaceAccount")
    )
}

#[cfg(test)]
#[path = "../tests/unit/type_classify.rs"]
mod tests;
