//! Handler return values: extracting `T` from `-> Result<T>` and generating
//! the code that stores it as the instruction's return data.

use {quote::quote, syn::Type};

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
/// Handles `Option<T>` here because a blanket impl conflicts with `impl<T: Pod>`.
pub(super) fn set_return_data_tokens(
    return_ty: &Option<Type>,
    set_return_data_call: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    let Some(return_ty) = return_ty else {
        return quote! {};
    };
    if let Some(_inner) = extract_option_inner(return_ty) {
        quote! {
            if let Ok(__value) = &__result {
                match __value {
                    Some(__inner) => {
                        let __encoded = naclac_lang::prelude::NaclacReturnData::to_return_data(__inner);
                        let mut __return_data = naclac_lang::prelude::Vec::with_capacity(1 + __encoded.len());
                        __return_data.push(1u8);
                        __return_data.extend_from_slice(&__encoded);
                        #set_return_data_call(&__return_data);
                    }
                    None => {
                        #set_return_data_call(&[0u8]);
                    }
                }
            }
        }
    } else {
        quote! {
            if let Ok(__value) = &__result {
                let __return_data = naclac_lang::prelude::NaclacReturnData::to_return_data(__value);
                #set_return_data_call(&__return_data);
            }
        }
    }
}
