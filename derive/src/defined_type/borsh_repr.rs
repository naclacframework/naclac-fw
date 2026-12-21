//! The Borsh representation of a `#[defined_type]`: the item unchanged apart
//! from `Clone` and the Borsh derives.

use {crate::common::derive_attrs::derive_attr_listing, proc_macro2::TokenStream};

/// Adds `Clone` if missing, Borsh derives, and `use_discriminant = true` on enums
/// in one `#[borsh(..)]` attribute (older `borsh-derive` rejects multiple).
pub(super) fn variant(input: &syn::DeriveInput, is_enum: bool, cfg: &TokenStream) -> TokenStream {
    let mut input = input.clone();
    if derive_attr_listing(&input.attrs, "Clone").is_none() {
        input.attrs.push(syn::parse_quote!(#[derive(Clone)]));
    }
    let borsh_attr = if is_enum {
        quote::quote! {
            #[borsh(crate = "naclac_lang::prelude::borsh", use_discriminant = true)]
        }
    } else {
        quote::quote! { #[borsh(crate = "naclac_lang::prelude::borsh")] }
    };
    quote::quote! {
        #cfg
        #[derive(naclac_lang::prelude::BorshSerialize, naclac_lang::prelude::BorshDeserialize)]
        #borsh_attr
        #input
    }
}
