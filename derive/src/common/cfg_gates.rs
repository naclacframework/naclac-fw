//! Per-layout `#[cfg(feature = ...)]` gates emitted into calling crates,
//! since proc macros cannot read the caller's active features.

use {proc_macro2::TokenStream, quote::quote};

pub(crate) fn zero_copy() -> TokenStream {
    quote! { #[cfg(feature = "bytemuck")] }
}

pub(crate) fn borsh() -> TokenStream {
    quote! { #[cfg(feature = "borsh")] }
}

pub(crate) fn wincode() -> TokenStream {
    quote! { #[cfg(feature = "wincode")] }
}
