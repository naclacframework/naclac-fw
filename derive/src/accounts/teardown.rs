//! The `teardown` method of an Accounts struct, run after the instruction
//! handler: checking `Migration` fields, shrinking `realloc` fields, PDA bump
//! write-back, saving mutated heap-layout accounts and closing accounts. Each
//! layout's statements carry that layout's own `#[cfg(...)]`, so exactly one
//! set compiles in the calling crate.

use {
    super::{
        bumps::Bumps,
        layout::Layout,
        variant::{Variant, Variants},
    },
    crate::accounts::field::{close_account, parser, realloc},
    proc_macro2::TokenStream,
    quote::quote,
};

/// The statements persisting each mutable account, gated by `cfg`. Empty for
/// the zero-copy layout, where an account derefs straight into its live data.
/// A field with `close` is skipped: its data is about to be deleted. One with
/// `owner = ..` may have belonged to another program from the start, which can
/// change it in a CPI, so it is saved only while this program owns it.
pub(super) fn save_logic(
    fields: &[parser::ParsedField],
    layout: Layout,
    cfg: &TokenStream,
) -> Vec<TokenStream> {
    if layout == Layout::ZeroCopy {
        return Vec::new();
    }
    let mut statements = Vec::new();
    for field in fields {
        let field_name = &field.ident;
        if field.is_mut && field.close_destination.is_none() {
            let mut save = quote! {
                naclac_lang::prelude::NaclacAccount::exit(__inner, program_id)?;
            };
            if field.owner.is_some() {
                save = quote! {
                    if naclac_lang::prelude::Owner::program_owner(__inner) == *program_id {
                        #save
                    }
                };
            }
            let statement = if field.is_optional {
                quote! { if let Some(__inner) = &self.#field_name { #save } }
            } else {
                quote! {{
                    let __inner = &self.#field_name;
                    #save
                }}
            };
            statements.push(quote! { #cfg #statement });
        }
    }
    statements
}

/// Writes computed auto-bumps back into mutable PDA accounts (even when
/// precomputed at compile time, since the account bytes still lack the bump).
/// A field with `close` is skipped: its data is about to be deleted.
pub(super) fn mut_bump_writeback(
    fields: &[parser::ParsedField],
    cfg: &TokenStream,
) -> Vec<TokenStream> {
    let mut statements = Vec::new();
    for field in fields {
        let name = &field.ident;
        if field.is_mut
            && field.close_destination.is_none()
            && field.pda_seed.is_some()
            && matches!(field.pda_bump, Some(parser::PdaBump::Auto))
        {
            if field.is_optional {
                statements.push(quote! {
                    #cfg
                    if let (Some(__acc), Some(__b)) = (self.#name.as_mut(), bumps.#name) {
                        naclac_lang::prelude::NaclacAccount::store_bump(__acc, __b);
                    }
                });
            } else {
                statements.push(quote! {
                    #cfg
                    naclac_lang::prelude::NaclacAccount::store_bump(&mut self.#name, bumps.#name);
                });
            }
        }
    }
    statements
}

/// Fails for a `Migration` field the handler left as the old type.
fn migration_checks(fields: &[parser::ParsedField]) -> Vec<TokenStream> {
    fields
        .iter()
        .filter(|field| {
            field.parse_error.is_none()
                && crate::type_classify::migration_types(&field.ty).is_some()
        })
        .map(|field| {
            let name = &field.ident;
            if field.is_optional {
                quote! {
                    if let Some(__inner) = &self.#name {
                        __inner.check_migrated()?;
                    }
                }
            } else {
                quote! { self.#name.check_migrated()?; }
            }
        })
        .collect()
}

pub(super) fn teardown_fn(
    fields: &[parser::ParsedField],
    bumps: &Bumps,
    variants: &Variants,
) -> TokenStream {
    let bumps_struct_name = &bumps.struct_name;
    let migration_checks = migration_checks(fields);
    let shrink_logic = realloc::generate_shrink_logic(fields);
    let close_logic = close_account::generate_close_logic(fields);
    let Variant {
        mut_bump_writeback: zc_mut_bump_writeback,
        ..
    } = &variants.zero_copy;
    let Variant {
        mut_bump_writeback: borsh_mut_bump_writeback,
        save_logic: borsh_save_logic,
        ..
    } = &variants.borsh;
    let Variant {
        mut_bump_writeback: wincode_mut_bump_writeback,
        save_logic: wincode_save_logic,
        ..
    } = &variants.wincode;
    quote! {
        /// Runs after the handler succeeds: the `Migration` checks, shrinking `realloc` fields,
        /// the PDA bump write-back, saving mutated heap-layout accounts, and `close`.
        #[inline(always)]
        pub fn teardown(&mut self, program_id: &naclac_lang::prelude::Address, bumps: &#bumps_struct_name) -> naclac_lang::prelude::Result {
            #(#migration_checks)*
            #(#shrink_logic)*
            #(#zc_mut_bump_writeback)*
            #(#borsh_mut_bump_writeback)*
            #(#borsh_save_logic)*
            #(#wincode_mut_bump_writeback)*
            #(#wincode_save_logic)*
            #(#close_logic)*
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/teardown.rs"]
mod tests;
