//! The pinocchio runtime's entry point for an Accounts struct: one unsafe
//! `load_and_validate` per layout that walks the serialized accounts in the
//! entrypoint buffer itself, checking each declared slot as it goes.

use {
    super::{
        signer::signer_flag,
        variant::{Variant, Variants},
        Shared,
    },
    proc_macro2::TokenStream,
    quote::quote,
};

/// The walk over the entrypoint input shared by every layout: declared-slot
/// header checks, the fast and slow account walks and the `__views` binding.
fn account_walk(shared: &Shared) -> TokenStream {
    let n_declared_accounts = shared.fields.len();
    let declared_checks: Vec<TokenStream> = shared
        .fields
        .iter()
        .map(|f| {
            let signer = signer_flag(f);
            let writable = f.is_mut;
            let executable = f.is_executable;
            let optional = f.is_optional;
            quote! {
                {
                    let (__expected, __mask) =
                        naclac_lang::prelude::account_header_check(#signer, #writable, #executable);
                    (__expected, __mask, #optional)
                }
            }
        })
        .collect();
    let mut declared_fast_checks = shared.fields.iter().enumerate().map(|(i, field)| {
        let i = proc_macro2::Literal::usize_unsuffixed(i);
        if field.is_dup {
            quote! {
                __cursor.try_declared_dup_fast(
                    __DECLARED_CHECKS[#i].0,
                    __DECLARED_CHECKS[#i].1,
                    &Self::MUT_MASK,
                )
            }
        } else if field.is_optional {
            quote! {
                __cursor.try_declared_optional_fast(
                    __DECLARED_CHECKS[#i].0,
                    __DECLARED_CHECKS[#i].1,
                )
            }
        } else {
            quote! {
                __cursor.try_declared_fast(__DECLARED_CHECKS[#i].0, __DECLARED_CHECKS[#i].1)
            }
        }
    });
    let needs_slow_walk = if let Some(first_fast_check) = declared_fast_checks.next() {
        let rest_fast_checks: Vec<TokenStream> = declared_fast_checks.collect();
        quote! {
            !unsafe { #first_fast_check #(&& #rest_fast_checks)* }
                || __num_accounts > #n_declared_accounts
        }
    } else {
        quote! { __num_accounts > 0 }
    };
    quote! {
        const __DECLARED_CHECKS: [(u32, u32, bool); #n_declared_accounts] =
            [#(#declared_checks),*];
        // SAFETY: `__num_accounts` is bounds-checked and fast checks stop at the first miss.
        if #needs_slow_walk {
            unsafe {
                __cursor.finish_walk_slow(
                    &__DECLARED_CHECKS,
                    __num_accounts,
                    &Self::MUT_MASK,
                    &Self::UNIQUE_MASK,
                )
            }?;
        }
        // SAFETY: every declared slot was initialized and `UncheckedAccount` is transparent.
        let __views = unsafe {
            &*(__lookup_ptr as *const [naclac_lang::prelude::AccountType; #n_declared_accounts])
        };
    }
}

/// Unsigned wrap checks both `num < N` and `num > LOOKUP_SLOTS` in one compare.
fn account_count_check(n_declared_accounts: usize) -> TokenStream {
    quote! {
        if __num_accounts.wrapping_sub(#n_declared_accounts)
            > Self::LOOKUP_SLOTS.wrapping_sub(#n_declared_accounts)
        {
            return Err(naclac_lang::prelude::account_count_error(
                __num_accounts,
                #n_declared_accounts,
            ));
        }
    }
}

fn load_and_validate_fn(shared: &Shared, cfg: TokenStream, variant: &Variant) -> TokenStream {
    let n_declared_accounts = shared.fields.len();
    let account_count_check = account_count_check(n_declared_accounts);
    let account_walk = account_walk(shared);
    let cursor_binding = if n_declared_accounts > 0 {
        quote! { let mut __cursor }
    } else {
        quote! { let __cursor }
    };
    let bumps_struct_name = &shared.bumps.struct_name;
    let bumps_instantiation = &shared.bumps.instantiation;
    let ix_deserializer = &variant.ix_deserializer;
    let field_loaders = &variant.field_loaders;
    let struct_instantiation = shared.struct_instantiation();
    let relational_checks = &shared.relational_checks;
    let created_flag_decls = crate::accounts::field::checks::created_flag_decls(shared.fields);
    let remaining_slice = if shared.remaining.is_some() {
        quote! {
            // SAFETY: when `__num_accounts > N`, the slow walk initialized `N..__num_accounts`.
            let __remaining: &'static [naclac_lang::prelude::AccountType] = unsafe {
                core::slice::from_raw_parts(
                    (__lookup_ptr as *const naclac_lang::prelude::AccountType).add(#n_declared_accounts),
                    __num_accounts.wrapping_sub(#n_declared_accounts),
                )
            };
        }
    } else {
        quote! {}
    };
    let remaining_build = super::remaining::build(shared, &quote! { __remaining });
    let checked_result = super::field_loaders::checked_result(
        quote! { #(#relational_checks)* },
        bumps_instantiation,
    );
    quote! {
        /// # Safety
        /// `__input` and `__num_accounts` must come from the entrypoint buffer,
        /// and `__lookup` must hold at least `Self::LOOKUP_SLOTS` unused slots.
        #cfg
        pub unsafe fn load_and_validate<const __NACLAC_IX_DISC_LEN: usize>(
            program_id: &'static naclac_lang::prelude::Address,
            __input: *mut u8,
            __num_accounts: usize,
            __lookup: *mut core::mem::MaybeUninit<naclac_lang::pinocchio::AccountView>,
            instruction_data: &[u8],
        ) -> Result<(Self, #bumps_struct_name), naclac_lang::prelude::ProgramError> {
            #account_count_check
            let __lookup_ptr = __lookup as *mut naclac_lang::pinocchio::AccountView;
            // SAFETY: `__input` and `__lookup` capacity match the contract and bounds check.
            #cursor_binding = unsafe {
                naclac_lang::prelude::AccountCursor::new(__input, __lookup_ptr, program_id)
            };
            #account_walk
            // Expected by `init_cpi` generated code.
            let accounts = __views;
            #ix_deserializer
            let __naclac_rent = naclac_lang::prelude::LazyRent::default();
            #created_flag_decls
            #(#field_loaders)*
            #remaining_slice
            #remaining_build
            let __me = Self { #(#struct_instantiation),* };
            #checked_result
        }
    }
}

/// The pinocchio `load_and_validate` for the zero-copy and Wincode layouts
/// (Borsh is solana-only).
pub(super) fn load_and_validate_fns(shared: &Shared, variants: &Variants) -> TokenStream {
    let zero_copy = load_and_validate_fn(
        shared,
        quote! { #[cfg(all(not(feature = "solana"), feature = "bytemuck"))] },
        &variants.zero_copy,
    );
    let wincode = load_and_validate_fn(
        shared,
        quote! { #[cfg(all(not(feature = "solana"), feature = "wincode"))] },
        &variants.wincode,
    );
    quote! {
        #zero_copy
        #wincode
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/pinocchio.rs"]
mod tests;
