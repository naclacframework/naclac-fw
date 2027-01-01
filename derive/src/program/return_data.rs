//! Handler return values: extracting `T` from `-> Result<T>` and generating
//! the code that stores it as the instruction's return data.

use {
    quote::{quote, quote_spanned},
    syn::{spanned::Spanned, Type},
};

/// Returns `Some(T)` for `-> Result<T>`, or `None` for bare `Result` / `Result<()>`.
pub(super) fn extract_result_return_type(output: &syn::ReturnType) -> Option<Type> {
    let syn::ReturnType::Type(_, ty) = output else {
        return None;
    };
    let Type::Path(type_path) = &**ty else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    if segment.ident != "Result" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    let syn::GenericArgument::Type(return_ty) = args.args.first()? else {
        return None;
    };
    if is_unit_type(return_ty) {
        None
    } else {
        Some(return_ty.clone())
    }
}

fn is_unit_type(ty: &Type) -> bool {
    matches!(ty, Type::Tuple(t) if t.elems.is_empty())
}

/// If `ty` is literally `Option<Inner>`, returns `Inner`.
fn extract_option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    if segment.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    let syn::GenericArgument::Type(inner) = args.args.first()? else {
        return None;
    };
    Some(inner)
}

/// Emits return-data encoding via `NaclacReturnData` for `Ok` values.
/// Handles `Option<T>` here because a blanket impl conflicts with `impl<T: Pod>`. A zero-copy
/// value has one size, so one the runtime would refuse is a compile error.
pub(super) fn set_return_data_tokens(
    return_ty: &Option<Type>,
    set_return_data_call: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    let Some(return_ty) = return_ty else {
        return quote! {};
    };
    if let Some(inner) = extract_option_inner(return_ty) {
        let size_check = size_check(inner, quote! { 1 + });
        quote! {
            #size_check
            if let Ok(__value) = &__result {
                match __value {
                    Some(__inner) => {
                        naclac_lang::prelude::NaclacReturnData::with_some_return_data(
                            __inner,
                            #set_return_data_call,
                        );
                    }
                    None => {
                        #set_return_data_call(&[0u8]);
                    }
                }
            }
        }
    } else {
        let size_check = size_check(return_ty, quote! {});
        quote! {
            #size_check
            if let Ok(__value) = &__result {
                naclac_lang::prelude::NaclacReturnData::with_return_data(
                    __value,
                    #set_return_data_call,
                );
            }
        }
    }
}

/// The compile-time check that a zero-copy `ty`, after the bytes `prefix` adds, fits return data.
fn size_check(ty: &Type, prefix: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    let zero_copy_cfg = crate::common::cfg_gates::zero_copy();
    quote_spanned! {ty.span()=>
        #zero_copy_cfg
        const _: () = if #prefix core::mem::size_of::<#ty>() > naclac_lang::RETURN_DATA_LIMIT {
            panic!(
                "Naclac Error: this handler returns more than 1024 bytes, the most the runtime \
                 accepts. Return a smaller type."
            )
        };
    }
}
