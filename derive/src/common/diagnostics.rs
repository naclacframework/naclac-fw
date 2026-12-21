//! Diagnostics shared by the attribute macros: rejecting an argument on an
//! attribute that takes none, and the silenceable heap-collection warning.

use proc_macro::TokenStream;

/// Returns a `compile_error!` when a no-arg attribute macro receives tokens.
pub(crate) fn reject_nonempty_attr(attr: &TokenStream, macro_name: &str) -> Option<TokenStream> {
    if attr.is_empty() {
        return None;
    }
    Some(
        syn::Error::new(
            proc_macro2::Span::call_site(),
            format!("Naclac Error: #[{macro_name}] does not take any arguments."),
        )
        .to_compile_error()
        .into(),
    )
}

/// Tokens that make the compiler print `note` as a warning, valid wherever an
/// item or a statement is. Stable proc macros cannot emit a warning directly,
/// so it is produced by calling a `#[deprecated]` function.
pub(crate) fn compiler_warning(note: &str) -> proc_macro2::TokenStream {
    quote::quote! {
        const _: () = {
            #[deprecated(note = #note)]
            const fn __naclac_warning() {}
            __naclac_warning();
        };
    }
}

/// Warns on a heap `Vec<T>`/`String` instruction arg in zero-copy mode.
/// Silenced via `#[allow_heap]` (not `#[allow(deprecated)]`) in the caller.
pub(crate) fn heap_collection_warning(
    arg_name: &str,
    found_ty: &str,
    suggested_ty: &str,
) -> proc_macro2::TokenStream {
    compiler_warning(&format!(
        "Naclac: argument `{arg_name}` is `{found_ty}`, which allocates and copies on every \
         call. Use `{suggested_ty}`, or add `#[allow_heap]` to silence this."
    ))
}
