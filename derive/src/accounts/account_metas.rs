//! The two array helpers on an Accounts struct that expose its accounts:
//! `to_account_metas` (off-chain, for building transactions) and
//! `to_unchecked_accounts` (on-chain and off-chain, e.g. for manual CPI).

use {
    super::{signer::signer_flag, Shared},
    proc_macro2::TokenStream,
    quote::quote,
};

/// Absent optional slots are sentinel-filled with `crate::ID` to keep arrays
/// fixed-size. `to_account_metas` is omitted on SBF to avoid dead `.so` code.
pub(super) fn account_helper_impls(shared: &Shared) -> TokenStream {
    let (impl_generics, ty_generics, where_clause) = shared.generics.split_for_impl();
    let struct_name = shared.struct_name;
    let n_fields = shared.fields.len();
    let is_signers: Vec<_> = shared.fields.iter().map(signer_flag).collect();
    let is_writables: Vec<_> = shared.fields.iter().map(|f| f.is_mut).collect();

    let account_meta_address_exprs: Vec<_> = shared
        .fields
        .iter()
        .map(|field| {
            let field_name = field.access();
            if field.is_optional {
                quote! {
                    match &self.#field_name {
                        Some(__inner) => naclac_lang::prelude::ToAddress::address(__inner),
                        None => crate::ID,
                    }
                }
            } else {
                quote! { naclac_lang::prelude::ToAddress::address(&self.#field_name) }
            }
        })
        .collect();

    let unchecked_account_exprs: Vec<_> = shared
        .fields
        .iter()
        .map(|field| {
            let field_name = field.access();
            if field.is_optional {
                quote! {
                    match &self.#field_name {
                        Some(__inner) => Some(naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(__inner)),
                        None => None,
                    }
                }
            } else {
                quote! { Some(naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(&self.#field_name)) }
            }
        })
        .collect();

    quote! {
        #[cfg(not(target_os = "solana"))]
        impl #impl_generics #struct_name #ty_generics #where_clause {
            pub fn to_account_metas(&self) -> [naclac_lang::prelude::AccountMeta; #n_fields] {
                [
                    #(
                        naclac_lang::prelude::AccountMeta {
                            address: #account_meta_address_exprs,
                            is_signer: #is_signers,
                            is_writable: #is_writables,
                        },
                    )*
                ]
            }
        }

        impl #impl_generics #struct_name #ty_generics #where_clause {
            pub fn to_unchecked_accounts(&self) -> [Option<naclac_lang::prelude::UncheckedAccount>; #n_fields] {
                [
                    #(
                        #unchecked_account_exprs,
                    )*
                ]
            }
        }
    }
}
