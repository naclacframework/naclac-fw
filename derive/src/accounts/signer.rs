//! Whether an Accounts field's account must be a signer, as a `bool`
//! expression the generated code evaluates.

use {crate::accounts::field::parser, quote::quote};

/// The `bool` expression for whether `field`'s account must be a signer: an
/// explicit `#[account(signer)]`, or its type's `NaclacAccount::IS_SIGNER`
/// (`field.ty` is already the inner type of an `Option<T>` field).
pub(super) fn signer_flag(field: &parser::ParsedField) -> proc_macro2::TokenStream {
    if field.is_signer {
        return quote! { true };
    }
    let ty = &field.ty;
    quote! { <#ty as naclac_lang::prelude::NaclacAccount>::IS_SIGNER }
}
