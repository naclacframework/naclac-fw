//! The zero-copy (`bytemuck`) representation of a `#[defined_type]`: a
//! `#[repr(C, packed)]` `Pod` struct, or an enum stored as its tag followed by
//! the active variant's fields through a generated `ZcCodec`.

use {
    crate::{common::derive_attrs::derive_attr_listing, pod_struct_checks, zc_enum},
    proc_macro2::TokenStream,
};

/// Errors under `cfg` when a non-heap struct also derives `Default`, since
/// zero-copy generates `Default` from `Zeroable`.
pub(super) fn default_derive_conflict(
    input: &syn::DeriveInput,
    original_data: &syn::Data,
    cfg: &TokenStream,
) -> TokenStream {
    let syn::Data::Struct(data_struct) = original_data else {
        return TokenStream::new();
    };
    let has_heap_field = data_struct.fields.iter().any(|f| {
        matches!(
            crate::type_classify::base_ident(&f.ty)
                .as_ref()
                .map(syn::Ident::to_string)
                .as_deref(),
            Some("Vec") | Some("String")
        )
    });
    if has_heap_field {
        return TokenStream::new();
    }
    let Some(attr) = derive_attr_listing(&input.attrs, "Default") else {
        return TokenStream::new();
    };
    let error = syn::Error::new_spanned(
        attr,
        "Naclac Error: remove this `#[derive(Default)]`; in the zero-copy layout \
         `#[defined_type]` already generates `Default`.",
    )
    .to_compile_error();
    quote::quote! { #cfg #error }
}

/// Emits a missing-`#[repr]` error plus the enum unchanged so uses resolve.
fn missing_repr(input: &syn::DeriveInput, cfg: &TokenStream) -> TokenStream {
    let error = syn::Error::new_spanned(
        &input.ident,
        "Naclac Error: a zero-copy `#[defined_type]` enum needs an explicit `#[repr(u8)]` (or another integer type) to fix its tag width.",
    )
    .to_compile_error();
    quote::quote! {
        #cfg
        #error

        #cfg
        #input
    }
}

/// Emits the zero-copy representation for `input`, adding `#[repr(C, packed)]`
/// and missing `Clone`/`Copy` derives. Leaves final attrs in `input.attrs`.
pub(super) fn variant(input: &mut syn::DeriveInput, cfg: &TokenStream) -> TokenStream {
    let ident = input.ident.clone();
    let generics = input.generics.clone();
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let mut repr_conflict = TokenStream::new();
    match &input.data {
        syn::Data::Enum(_) => {
            if naclac_syn::discriminator::detect_enum_repr(&input.attrs).is_none() {
                return missing_repr(input, cfg);
            }
        }
        syn::Data::Struct(_) => {
            match pod_struct_checks::repr_error(
                &input.attrs,
                "a zero-copy `#[defined_type]` struct",
            ) {
                Some(error) => repr_conflict = error.to_compile_error(),
                None => input.attrs.push(syn::parse_quote!(#[repr(C, packed)])),
            }
        }
        syn::Data::Union(_) => {}
    }

    // Add only missing `Clone`/`Copy` derives to avoid duplicate-derive errors.
    let has_clone = derive_attr_listing(&input.attrs, "Clone").is_some();
    let has_copy = derive_attr_listing(&input.attrs, "Copy").is_some();
    if has_clone && !has_copy {
        input.attrs.push(syn::parse_quote!(#[derive(Copy)]));
    } else if has_copy && !has_clone {
        input.attrs.push(syn::parse_quote!(#[derive(Clone)]));
    } else if !has_clone && !has_copy {
        input.attrs.push(syn::parse_quote!(#[derive(Clone, Copy)]));
    }

    match &input.data {
        syn::Data::Enum(data_enum) => {
            let tag_ty: syn::Type = {
                let Some(named) = naclac_syn::discriminator::detect_enum_repr(&input.attrs) else {
                    return missing_repr(input, cfg);
                };
                match syn::parse_str(&named) {
                    Ok(tag_ty) => tag_ty,
                    Err(error) => return error.to_compile_error(),
                }
            };
            let codec_items = zc_enum::generate(&ident, &data_enum.variants, &tag_ty, cfg);
            quote::quote! {
                #cfg
                #input

                #codec_items

                #cfg
                impl #impl_generics naclac_lang::prelude::NaclacPod for #ident #ty_generics #where_clause {
                    #[inline(always)]
                    fn naclac_from_bytes(data: &[u8]) -> Self {
                        <Self as naclac_lang::prelude::ZcCodec>::decode(data)
                            .unwrap_or_else(|| panic!("defined_type: invalid enum discriminant in account/instruction bytes"))
                    }
                    #[inline(always)]
                    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
                        <Self as naclac_lang::prelude::ZcCodec>::decode(data)
                    }
                    #[inline(always)]
                    fn naclac_size() -> usize {
                        <Self as naclac_lang::prelude::ZcCodec>::SIZE
                    }
                }
            }
        }
        syn::Data::Struct(data_struct) => {
            let pod_checks = pod_struct_checks::generate(&ident, &data_struct.fields, cfg);
            let pod_validate = pod_struct_checks::validate_impl(&ident, &data_struct.fields, cfg);
            quote::quote! {
                #cfg
                #repr_conflict

                #cfg
                #input

                #pod_checks

                #pod_validate

                // SAFETY: `#[repr(C, packed)]`, `Copy`, and `pod_checks` guarantee
                // alignment 1, no padding, and `Pod` fields.
                #cfg
                unsafe impl #impl_generics naclac_lang::prelude::Pod for #ident #ty_generics #where_clause {}
                // SAFETY: zeroed memory is valid for all `Pod` types.
                #cfg
                unsafe impl #impl_generics naclac_lang::prelude::Zeroable for #ident #ty_generics #where_clause {}

                // `Zeroable` covers arrays longer than `#[derive(Default)]`'s limit of 32.
                #cfg
                impl #impl_generics core::default::Default for #ident #ty_generics #where_clause {
                    fn default() -> Self {
                        naclac_lang::prelude::bytemuck::Zeroable::zeroed()
                    }
                }

                #cfg
                impl #impl_generics naclac_lang::prelude::ZcCodec for #ident #ty_generics #where_clause {
                    const SIZE: usize = core::mem::size_of::<Self>();

                    fn encode(&self, out: &mut [u8]) {
                        naclac_lang::prelude::encode_pod(self, out);
                    }

                    fn decode(bytes: &[u8]) -> Option<Self> {
                        naclac_lang::prelude::decode_validated(bytes)
                    }
                }

                #cfg
                impl #impl_generics naclac_lang::prelude::NaclacPod for #ident #ty_generics #where_clause {
                    #[inline(always)]
                    fn naclac_from_bytes(data: &[u8]) -> Self {
                        naclac_lang::prelude::decode_validated(data)
                            .expect("defined_type: stored bytes failed validation")
                    }
                    #[inline(always)]
                    fn naclac_try_from_bytes(data: &[u8]) -> Option<Self> {
                        naclac_lang::prelude::decode_validated(data)
                    }
                    #[inline(always)]
                    fn naclac_size() -> usize {
                        core::mem::size_of::<Self>()
                    }
                }
            }
        }
        syn::Data::Union(_) => TokenStream::new(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/defined_type/zero_copy.rs"]
mod tests;
