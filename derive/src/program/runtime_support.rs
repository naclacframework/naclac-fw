//! Program-level support code: the panic support every program carries.

use quote::quote;

/// Emits `#![no_std]` panic support unless `no-entrypoint` is active.
pub(super) fn panic_support_tokens() -> proc_macro2::TokenStream {
    quote! {
        #[cfg(not(feature = "no-entrypoint"))]
        naclac_lang::__naclac_panic_handler!();
    }
}
