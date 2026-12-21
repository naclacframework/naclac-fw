//! Dynamic resizing codegen for `#[account(realloc = .., realloc::payer = ..)]`.

use {
    crate::accounts::field::parser::{ParsedField, ReallocSpace},
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
};

/// Emits resize + rent-transfer logic. Rejects sizes below `T::SPACE` on
/// `Account<T>` fields using `realloc = <expr>`.
pub fn generate_realloc_logic(fields: &[ParsedField]) -> Vec<TokenStream> {
    let mut reallocs = Vec::new();

    for field in fields {
        if let Some(realloc_config) = &field.realloc {
            let target_ident = &field.ident;
            let payer_ident = &realloc_config.payer;
            // Pre-evaluated in `load_and_validate` and carried via `Bumps` because
            // `teardown` lacks `#[instruction(..)]` locals.
            let space_var = format_ident!("__realloc_space_{}", target_ident);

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

/// Sizes `realloc::any_of = [..]` from the matching type's `SPACE`.
/// `field_name` must already be bound in scope. `grow_only` clamps to the
/// current length so unauthenticated callers cannot shrink accounts for rent.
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
                <#ty>::SPACE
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

#[cfg(test)]
#[path = "../../../tests/unit/accounts/field/realloc.rs"]
mod tests;
