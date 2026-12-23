//! The `LoadableAccounts` impls of the solana runtime (one per layout), the
//! `MUT_MASK` and `UNIQUE_MASK` constants that mark which declared slots must
//! not be duplicated, and the per-field `<FIELD>_INDEX` slot constants.

use {
    super::{
        field::parser::ParsedField,
        variant::{Variant, Variants},
        Shared,
    },
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
    syn::ext::IdentExt,
};

/// One `pub const <FIELD>_INDEX: usize` per declared field so hand-built
/// wrappers report the matching account slot in errors.
pub(super) fn field_index_consts(shared: &Shared) -> TokenStream {
    let consts = shared.fields.iter().map(|field| {
        let name = format_ident!(
            "{}_INDEX",
            field.ident.unraw().to_string().to_uppercase(),
            span = field.ident.span()
        );
        let index = field.index;
        quote! { pub const #name: usize = #index; }
    });
    quote! { #(#consts)* }
}

/// A `[u64; 4]` slot mask with a bit per declared field accepted by `selected`.
fn slot_mask_body(shared: &Shared, selected: fn(&ParsedField) -> bool) -> TokenStream {
    let mask_steps: Vec<_> = shared
        .fields
        .iter()
        .enumerate()
        .filter_map(|(i, field)| {
            if selected(field) {
                Some(quote! {
                    __mask = naclac_lang::prelude::mut_mask_set_bit(__mask, #i);
                })
            } else {
                None
            }
        })
        .collect();

    if mask_steps.is_empty() {
        quote! { [0u64; 4] }
    } else {
        quote! {{
            let mut __mask = [0u64; 4];
            #(#mask_steps)*
            __mask
        }}
    }
}

/// Rejects structs exceeding `MAX_ACCOUNT_ENTRIES` across masks and lookup slots.
pub(super) fn declared_count_guard(n_declared_accounts: usize) -> TokenStream {
    let message = "Naclac Error: this Accounts struct declares more accounts than one \
                   instruction can carry. Split it into smaller structs.";
    quote! {
        const _: () = assert!(
            #n_declared_accounts <= naclac_lang::prelude::MAX_ACCOUNT_ENTRIES,
            #message
        );
    }
}

/// The `MUT_MASK` value: a bit per declared slot that is mutable and not an
/// `alias`. No account in such a slot may appear in any other slot.
pub(super) fn mut_mask_body(shared: &Shared) -> TokenStream {
    let declared = slot_mask_body(shared, |field| field.is_mut && !field.is_alias);
    if shared.remaining.is_some_and(|remaining| remaining.mutable) {
        with_list_slots(declared, shared.fields.len())
    } else {
        declared
    }
}

/// `mask` with every slot from `first` to the struct's `LOOKUP_SLOTS` set: the
/// slots a `mut` `Remaining` list can occupy, which no other account may repeat.
fn with_list_slots(mask: TokenStream, first: usize) -> TokenStream {
    quote! {{
        let mut __mask = #mask;
        let mut __slot = #first;
        while __slot < Self::LOOKUP_SLOTS {
            __mask = naclac_lang::prelude::mut_mask_set_bit(__mask, __slot);
            __slot += 1;
        }
        __mask
    }}
}

/// The `UNIQUE_MASK` value: a bit per declared slot that is neither `dup` nor
/// an `alias`. Such a slot may not repeat an earlier account.
pub(super) fn unique_mask_body(shared: &Shared) -> TokenStream {
    slot_mask_body(shared, |field| !field.is_dup && !field.is_alias)
}

/// Rejects trailing accounts duplicating a declared mutable non-alias slot.
/// Pinocchio enforces this via cursor duplicate markers instead.
fn remaining_dup_check(shared: &Shared) -> TokenStream {
    if shared.remaining.is_none() {
        return quote! {};
    }
    let n_declared_accounts = shared.fields.len();
    let items: Vec<TokenStream> = shared
        .fields
        .iter()
        .filter(|f| f.is_mut && !f.is_alias)
        .map(|f| {
            let name = &f.ident;
            let compare = quote! {
                let __rem_addr = naclac_lang::prelude::ToAddress::address(__rem_acc);
                if naclac_lang::prelude::ToAddress::address(__decl) == __rem_addr {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintDuplicateMutableAccount.err(__rem_check_idx));
                }
            };
            if f.is_optional {
                quote! {
                    if let Some(__decl) = &__me.#name {
                        #compare
                    }
                }
            } else {
                quote! {
                    {
                        let __decl = &__me.#name;
                        #compare
                    }
                }
            }
        })
        .collect();
    if items.is_empty() {
        quote! {}
    } else {
        quote! {
            {
                let mut __rem_check_idx = #n_declared_accounts;
                for __rem_acc in remaining_accounts {
                    #(#items)*
                    __rem_check_idx += 1;
                }
            }
        }
    }
}

fn loadable_impl(shared: &Shared, cfg: &TokenStream, variant: &Variant) -> TokenStream {
    let struct_name = shared.struct_name;
    let (_, ty_generics, where_clause) = shared.generics.split_for_impl();
    let n_declared_accounts = shared.fields.len();
    let bumps_struct_name = &shared.bumps.struct_name;
    let bumps_instantiation = &shared.bumps.instantiation;
    let ix_deserializer = &variant.ix_deserializer;
    let field_loaders = &variant.field_loaders;
    let struct_instantiation = shared.struct_instantiation();
    let relational_checks = &shared.relational_checks;
    let created_flag_decls = crate::accounts::field::checks::created_flag_decls(shared.fields);
    let remaining_dup_check = remaining_dup_check(shared);
    let remaining_build = super::remaining::build(shared, &quote! { remaining_accounts });
    let remaining_accounts_decl = if shared.remaining.is_some() {
        quote! { let remaining_accounts = &accounts[#n_declared_accounts..]; }
    } else {
        quote! {}
    };
    let checked_result = super::field_loaders::checked_result(
        quote! {
            #remaining_dup_check
            #(#relational_checks)*
        },
        bumps_instantiation,
    );
    quote! {
        #cfg
        impl<'a> naclac_lang::prelude::LoadableAccounts<'a> for #struct_name #ty_generics #where_clause {
            type Payload = Self;

            fn load_and_validate<const __NACLAC_IX_DISC_LEN: usize>(
                program_id: &naclac_lang::prelude::Address,
                accounts: &'a [naclac_lang::prelude::AccountType],
                instruction_data: &[u8],
                __duplicates: Option<&naclac_lang::prelude::DuplicateSlots>,
            ) -> naclac_lang::prelude::ValidationResult<Self::Payload, #bumps_struct_name> {
                if accounts.len().wrapping_sub(#n_declared_accounts)
                    > Self::LOOKUP_SLOTS.wrapping_sub(#n_declared_accounts)
                {
                    return Err(naclac_lang::prelude::account_count_error(
                        accounts.len(),
                        #n_declared_accounts,
                    ));
                }
                if let Some(__dups) = __duplicates {
                    __dups.check(&Self::MUT_MASK, &Self::UNIQUE_MASK)?;
                }
                let __views = accounts;
                #ix_deserializer
                let __naclac_rent = naclac_lang::prelude::LazyRent::default();
                #created_flag_decls
                #(#field_loaders)*
                #remaining_accounts_decl
                #remaining_build
                let __me = Self { #(#struct_instantiation),* };
                #checked_result
            }

            #[inline(always)]
            fn as_mut_payload(payload: &mut Self::Payload) -> &mut Self {
                payload
            }

            #[inline(always)]
            fn teardown_payload(payload: &mut Self::Payload, program_id: &naclac_lang::prelude::Address, bumps: &#bumps_struct_name) -> Result<(), naclac_lang::prelude::ProgramError> {
                payload.teardown(program_id, bumps)
            }
        }
    }
}

/// `LoadableAccounts` impls for the solana runtime (`borsh` is solana-only).
pub(super) fn loadable_impls(shared: &Shared, variants: &Variants) -> TokenStream {
    let zero_copy = loadable_impl(
        shared,
        &quote! { #[cfg(all(feature = "solana", feature = "bytemuck"))] },
        &variants.zero_copy,
    );
    let borsh = loadable_impl(
        shared,
        &quote! { #[cfg(feature = "borsh")] },
        &variants.borsh,
    );
    let wincode = loadable_impl(
        shared,
        &quote! { #[cfg(all(feature = "solana", feature = "wincode"))] },
        &variants.wincode,
    );
    quote! {
        #zero_copy
        #borsh
        #wincode
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/loadable.rs"]
mod tests;
