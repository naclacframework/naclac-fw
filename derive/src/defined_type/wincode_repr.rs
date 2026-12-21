//! The Wincode representation of a `#[defined_type]`: the item unchanged apart
//! from `Clone`, the Wincode derives and an explicit tag on every enum variant.

use {crate::common::derive_attrs::derive_attr_listing, proc_macro2::TokenStream};

/// Adds `Clone` if missing, Wincode derives, and explicit `#[wincode(tag = N)]`
/// per variant so tags match `naclac_syn::discriminator::variant_discriminants`.
pub(super) fn variant(input: &syn::DeriveInput, cfg: &TokenStream) -> TokenStream {
    let mut input = input.clone();
    if derive_attr_listing(&input.attrs, "Clone").is_none() {
        input.attrs.push(syn::parse_quote!(#[derive(Clone)]));
    }
    if let syn::Data::Enum(data_enum) = &mut input.data {
        let discriminants =
            naclac_syn::discriminator::variant_discriminants(data_enum.variants.iter());
        for (variant, discriminant) in data_enum.variants.iter_mut().zip(discriminants.iter()) {
            let tag_lit = syn::LitInt::new(&discriminant.to_string(), variant.ident.span());
            variant
                .attrs
                .push(syn::parse_quote!(#[wincode(tag = #tag_lit)]));
        }
    }
    quote::quote! {
        #cfg
        #[derive(naclac_lang::prelude::SchemaWrite, naclac_lang::prelude::SchemaRead)]
        #[wincode(crate = "naclac_lang::prelude::wincode")]
        #input
    }
}
