//! # Instruction Account Reallocation Logic
//!
//! Generates the dynamic account resizing logic for accounts marked with
//! `#[account(realloc = space, realloc::payer = payer)]`.

use {
    crate::accounts::field::parser::{ParsedField, ReallocSpace},
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
};

/// Generates account reallocation logic.
///
/// Implements `resize` and handles the necessary System Program CPI to transfer
/// lamports to maintain rent-exemption for the new account size.
///
/// On an `Account<T>` field with `realloc = <expr>`, a size below `T::SPACE`
/// fails with `AccountDataTooSmall` before anything is resized or paid. The
/// check is the same in every runtime and layout.
pub fn generate_realloc_logic(fields: &[ParsedField]) -> Vec<TokenStream> {
    let mut reallocs = Vec::new();

    for field in fields {
        if let Some(realloc_config) = &field.realloc {
            let target_ident = &field.ident;
            let payer_ident = &realloc_config.payer;
            // The space expression may reference an `#[instruction(...)]` argument,
            // which only exists as a local inside `load_and_validate` — not here in
            // `teardown`. It's pre-evaluated there and threaded through via a
            // dedicated field on the `Bumps` companion struct (accounts/bumps.rs),
            // the same channel bump seeds already use to cross that boundary.
            let space_var = format_ident!("__realloc_space_{}", target_ident);

            // The rent/CPI logic itself lives in `naclac_lang::prelude::
            // resize_with_rent` (core/src/realloc.rs) so this
            // constraint and a handler calling that function manually can
            // never drift apart. `resize()` zeroes the bytes it grows on both
            // runtimes, so there is no option to skip that.
            let floor_check = match (
                &realloc_config.space,
                crate::type_classify::account_inner_type(&field.ty),
            ) {
                (ReallocSpace::Expr(_), Some(inner)) => {
                    let idx = field.index;
                    quote! {
                        if new_space < <#inner>::SPACE {
                            return Err(naclac_lang::prelude::NaclacError::AccountDataTooSmall.err(#idx));
                        }
                    }
                }
                _ => quote! {},
            };
            let realloc_body = quote! {
                let new_space = bumps.#space_var;
                #floor_check
                naclac_lang::prelude::resize_with_rent(__target, &mut self.#payer_ident, new_space)?;
            };

            // An absent optional target has nothing to resize — skip
            // entirely. A present one goes through exactly the same
            // realloc logic a required field would, via `__target` bound
            // to the inner value.
            if field.is_optional {
                reallocs.push(quote! {
                    if let Some(__target) = self.#target_ident.as_mut() {
                        #realloc_body
                    }
                });
            } else {
                reallocs.push(quote! {
                    {
                        let __target = &mut self.#target_ident;
                        #realloc_body
                    }
                });
            }
        }
    }

    reallocs
}

/// Builds the size-computing block for `realloc::any_of = [Type, ...]`:
/// reads the field's own raw discriminator bytes and looks up the matching
/// type's current compiled size, rejecting any discriminator not in the
/// list. `field_name` must already be bound in scope as the field's raw
/// `UncheckedAccount` local (true for every field inside `load_and_validate`,
/// where this is spliced — see `accounts/field_loaders.rs`'s per-field
/// `let #field_name = ...` binding).
///
/// `grow_only` (`realloc::grow_only`): clamps the result to never go
/// below the account's current length, even if the matched type's compiled
/// size is smaller. `any_of` has no dedicated authority account — any
/// signer may call it against any account it matches — so an unrestricted
/// shrink would let any caller collect the freed rent via `realloc::payer`
/// from an account they don't own, the moment any listed type's compiled
/// size ever decreases.
pub fn generate_any_of_space_expr(
    field_name: &syn::Ident,
    types: &[syn::Type],
    idx: usize,
    grow_only: bool,
) -> TokenStream {
    let arms = types.iter().map(|ty| {
        quote! {
            if __data.len() >= <#ty as naclac_lang::prelude::Discriminator>::DISCRIMINATOR.len()
                && &__data[..<#ty as naclac_lang::prelude::Discriminator>::DISCRIMINATOR.len()]
                    == <#ty as naclac_lang::prelude::Discriminator>::DISCRIMINATOR
            {
                <#ty as naclac_lang::prelude::Discriminator>::DISCRIMINATOR.len()
                    + core::mem::size_of::<#ty>()
            }
        }
    });

    let matched_size = quote! {
        #(#arms else)* {
            return Err(naclac_lang::prelude::NaclacError::InvalidAccountDiscriminator.err(#idx));
        }
    };

    let min_disc_len = quote! {
        {
            let mut __min = usize::MAX;
            #(
                let __len = <#types as naclac_lang::prelude::Discriminator>::DISCRIMINATOR.len();
                if __len < __min {
                    __min = __len;
                }
            )*
            __min
        }
    };

    if grow_only {
        quote! {
            {
                let __data = #field_name.try_borrow_data()?;
                if __data.len() < #min_disc_len {
                    return Err(naclac_lang::prelude::NaclacError::AccountDataTooSmall.err(#idx));
                }
                let __current_len = __data.len();
                let __matched_size = #matched_size;
                drop(__data);
                core::cmp::max(__current_len, __matched_size)
            }
        }
    } else {
        quote! {
            {
                let __data = #field_name.try_borrow_data()?;
                if __data.len() < #min_disc_len {
                    return Err(naclac_lang::prelude::NaclacError::AccountDataTooSmall.err(#idx));
                }
                let __matched_size = #matched_size;
                drop(__data);
                __matched_size
            }
        }
    }
}
