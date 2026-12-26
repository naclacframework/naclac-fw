//! Dynamic resizing codegen for `#[account(realloc = .., realloc::payer = ..)]`.

use {
    crate::accounts::field::parser::{access_of, ParsedField, ReallocSpace},
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
};

/// The type a field's account holds when the instruction ends, if it names one.
fn stored_type(ty: &syn::Type) -> Option<&syn::Type> {
    match crate::type_classify::migration_types(ty) {
        Some((_, new)) => Some(new),
        None => crate::type_classify::account_inner_type(ty),
    }
}

/// Grows each `realloc` field of the loaded struct `receiver` to the size `bumps` carries, for
/// the end of loading, so the handler sees the new space. Rejects `realloc = <expr>` sizes below
/// the `SPACE` of the field's `stored_type`.
pub fn generate_grow_logic(
    fields: &[ParsedField],
    receiver: &TokenStream,
    bumps: &TokenStream,
) -> Vec<TokenStream> {
    resize_each(fields, receiver, bumps, |field, new_space, resize_args| {
        let floor_check = match (
            field.realloc.as_ref().map(|config| &config.space),
            stored_type(&field.ty),
        ) {
            (Some(ReallocSpace::Expr(_)), Some(inner)) => {
                let idx = field.index;
                quote! {
                    if #new_space < <#inner>::SPACE {
                        return Err(naclac_lang::prelude::NaclacError::AccountDataTooSmall.err(#idx));
                    }
                }
            }
            _ => quote! {},
        };
        quote! {
            #floor_check
            naclac_lang::prelude::grow_with_rent(#resize_args)?;
        }
    })
}

/// Shrinks each `realloc` field of `self`, for `teardown`. It runs after the handler because the
/// rent refund makes any later CPI that is not given both accounts fail.
pub fn generate_shrink_logic(fields: &[ParsedField]) -> Vec<TokenStream> {
    let (receiver, bumps) = (quote! { self }, quote! { bumps });
    resize_each(fields, &receiver, &bumps, |_, _, resize_args| {
        quote! { naclac_lang::prelude::shrink_with_rent(#resize_args)?; }
    })
}

/// `body(field, new_space, resize_args)` for every present `realloc` field.
fn resize_each(
    fields: &[ParsedField],
    receiver: &TokenStream,
    bumps: &TokenStream,
    body: impl Fn(&ParsedField, &TokenStream, &TokenStream) -> TokenStream,
) -> Vec<TokenStream> {
    let mut statements = Vec::new();
    for field in fields.iter().filter(|field| field.parse_error.is_none()) {
        let Some(config) = &field.realloc else {
            continue;
        };
        let target = field.access();
        let payer = access_of(&config.payer, fields);
        // Evaluated while loading and carried in `Bumps`: `teardown` has no `#[instruction(..)]`
        // locals.
        let space_var = format_ident!("__realloc_space_{}", field.ident);
        let new_space = quote! { #bumps.#space_var };
        let resize_args = quote! { __target, &mut #receiver.#payer, #new_space };
        let body = body(field, &new_space, &resize_args);
        let statement = if field.is_optional {
            quote! {
                if let Some(__target) = #receiver.#target.as_mut() {
                    #body
                }
            }
        } else {
            quote! {
                {
                    let __target = &mut #receiver.#target;
                    #body
                }
            }
        };
        statements.push(statement);
    }
    statements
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
