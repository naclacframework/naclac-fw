//! `cpi_handles` on an Accounts struct: every account's CPI handle at once, for a call such as
//! the token `batch` that names one account in several places. A `mut` account gives a
//! `CpiHandleMut` and any other a `CpiHandle`, so a call that writes to an account can only be
//! given one the struct declares `mut`. A program stays itself, as calls are methods on it.

use {
    crate::{accounts::field::parser::ParsedField, type_classify},
    proc_macro2::{Ident, Span, TokenStream},
    quote::{format_ident, quote},
};

pub(super) struct CpiHandles {
    pub(super) struct_def: TokenStream,
    pub(super) method: TokenStream,
}

/// The `<Struct>CpiHandles` struct and the method that builds it. A group's accounts are fields of
/// their own names. Every name has the call-site span, which keeps rustc from reporting handles
/// the program does not use.
pub(super) fn build(
    vis: &syn::Visibility,
    struct_name: &Ident,
    fields: &[ParsedField],
) -> CpiHandles {
    let handles_name = format_ident!("{}CpiHandles", struct_name, span = Span::call_site());
    let accounts: Vec<&ParsedField> = fields
        .iter()
        .filter(|field| field.parse_error.is_none())
        .collect();
    if accounts.is_empty() {
        return CpiHandles {
            struct_def: TokenStream::new(),
            method: TokenStream::new(),
        };
    }
    let names: Vec<Ident> = accounts
        .iter()
        .map(|field| {
            let mut name = field.ident.clone();
            name.set_span(Span::call_site());
            name
        })
        .collect();
    let types = accounts.iter().map(|field| handle_type(field));
    let values = accounts.iter().map(|field| handle_value(field));

    CpiHandles {
        struct_def: quote! {
            #vis struct #handles_name<'a> {
                #( pub #names: #types, )*
            }
        },
        method: quote! {
            /// The CPI handles of these accounts, which stay borrowed while any handle is used.
            #[inline(always)]
            pub fn cpi_handles(&mut self) -> #handles_name<'_> {
                #handles_name {
                    #( #names: #values, )*
                }
            }
        },
    }
}

fn is_program(field: &ParsedField) -> bool {
    type_classify::is_exactly(&field.ty, "Program")
        || type_classify::is_exactly(&field.ty, "Interface")
}

fn handle_type(field: &ParsedField) -> TokenStream {
    let ty = &field.ty;
    let handle = if is_program(field) {
        quote! { &'a #ty }
    } else if field.is_mut {
        quote! { naclac_lang::prelude::CpiHandleMut<'a> }
    } else {
        quote! { naclac_lang::prelude::CpiHandle<'a> }
    };
    if field.is_optional {
        quote! { ::core::option::Option<#handle> }
    } else {
        handle
    }
}

fn handle_value(field: &ParsedField) -> TokenStream {
    let access = field.access();
    let (to_handle, borrow) = if field.is_mut {
        (
            quote! { naclac_lang::prelude::ToCpiHandleMut::to_cpi_handle_mut },
            quote! { &mut },
        )
    } else {
        (
            quote! { naclac_lang::prelude::ToCpiHandle::to_cpi_handle },
            quote! { & },
        )
    };
    match (is_program(field), field.is_optional) {
        (true, true) => quote! { self.#access.as_ref() },
        (true, false) => quote! { &self.#access },
        (false, true) if field.is_mut => quote! { self.#access.as_mut().map(#to_handle) },
        (false, true) => quote! { self.#access.as_ref().map(#to_handle) },
        (false, false) => quote! { #to_handle(#borrow self.#access) },
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/cpi_handles.rs"]
mod tests;
