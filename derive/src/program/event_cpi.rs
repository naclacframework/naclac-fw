//! The event-CPI receive side of `#[program]`: the dispatch arm and the
//! `__naclac_receive_event_cpi` function that accept an `emit_cpi!`
//! self-invocation, live only when some handler's accounts struct carries
//! `#[event_cpi]`.

use {
    super::{discriminators::disc_arm_literal, handler::ProgramCtx},
    proc_macro2::TokenStream,
    quote::quote,
    syn::Item,
};

pub(super) struct EventCpi {
    pub(super) event_tag_bytes: Vec<u8>,
    pub(super) items: Vec<Item>,
    pub(super) dispatch_arm: (TokenStream, TokenStream),
    pub(super) receive_fns: TokenStream,
}

/// Emits event-CPI receive code, enabled by const OR over
/// `EventCpiAccounts::NEEDS_EVENT_CPI`. Any handler sharing the tag conflicts.
pub(super) fn expand(ctx: &ProgramCtx, event_cpi_ctx_structs: &[syn::Path]) -> EventCpi {
    let ix_disc_len = ctx.ix_disc_len;
    let mod_name = ctx.mod_name;
    let ix_disc_by_name = ctx.ix_disc_by_name;
    let mut items: Vec<Item> = Vec::new();

    let event_tag_bytes = naclac_syn::discriminator::event_dispatch_tag(ix_disc_len);
    let colliding_handlers: Vec<&String> = ix_disc_by_name
        .iter()
        .filter(|(_, bytes)| **bytes == event_tag_bytes)
        .map(|(name, _)| name)
        .collect();
    items.push(syn::parse_quote! {
        pub(super) const __NACLAC_NEEDS_EVENT_CPI: bool =
            false #(|| <#event_cpi_ctx_structs as naclac_lang::prelude::EventCpiAccounts>::NEEDS_EVENT_CPI)*;
    });
    let mut tagged_ctx_structs: Vec<&syn::Path> = Vec::new();
    for ctx_struct in event_cpi_ctx_structs {
        let already_tagged = tagged_ctx_structs
            .iter()
            .any(|seen| quote!(#seen).to_string() == quote!(#ctx_struct).to_string());
        if !already_tagged {
            tagged_ctx_structs.push(ctx_struct);
        }
    }
    for ctx_struct in tagged_ctx_structs {
        items.push(syn::parse_quote! {
            impl naclac_lang::prelude::EventCpiTag for #ctx_struct {
                const EVENT_DISPATCH_TAG: &'static [u8] = &[#(#event_tag_bytes),*];
            }
        });
    }
    if !colliding_handlers.is_empty() {
        let names = colliding_handlers
            .iter()
            .map(|n| n.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let msg = format!(
            "Naclac Error: instruction(s) [{names}] use the discriminator reserved for \
             event-CPI ({event_tag_bytes:?}), which this program needs for `#[event_cpi]`. Set \
             a different `#[discriminator = ...]`."
        );
        items.push(syn::parse_quote! {
            const _: () = {
                if __NACLAC_NEEDS_EVENT_CPI {
                    panic!(#msg);
                }
            };
        });
    }

    let event_tag_literal = disc_arm_literal(ix_disc_len, &event_tag_bytes);
    let dispatch_arm = (
        quote! { #event_tag_literal if #mod_name::__NACLAC_NEEDS_EVENT_CPI },
        quote! {
            #[cfg(not(feature = "solana"))]
            { __naclac_receive_event_cpi(input, num_accounts) }
            #[cfg(feature = "solana")]
            { __naclac_receive_event_cpi(accounts) }
        },
    );
    let event_cpi_receive_fns = quote! {
        const __NACLAC_EVENT_AUTHORITY: (naclac_lang::prelude::Address, u8) =
            naclac_lang::prelude::find_program_address_const(&[b"__event_authority"], &crate::ID);

        #[cfg(not(feature = "solana"))]
        #[inline(always)]
        fn __naclac_receive_event_cpi(input: *mut u8, num_accounts: usize) -> naclac_lang::prelude::ProgramResult {
            {
                if num_accounts == 0 {
                    return Err(naclac_lang::prelude::NaclacError::NotEnoughAccountKeys.err(0));
                }
                // SAFETY: `num_accounts > 0`; first entry starts at `input + 8`, never dup.
                let __ea = unsafe {
                    naclac_lang::pinocchio::AccountView::new_unchecked(
                        input.add(8) as *mut naclac_lang::pinocchio::account::RuntimeAccount,
                    )
                };
                if !__ea.is_signer() {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintSigner.err(0));
                }
                if naclac_lang::prelude::Address::from_address_ref(__ea.address()) != &__NACLAC_EVENT_AUTHORITY.0 {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(0));
                }
                Ok(())
            }
        }

        #[cfg(feature = "solana")]
        #[inline(always)]
        fn __naclac_receive_event_cpi(accounts: &[naclac_lang::prelude::AccountType]) -> naclac_lang::prelude::Result {
            {
                let __ea_slice: &[naclac_lang::prelude::AccountType] = accounts;
                let Some(__ea) = __ea_slice.first() else {
                    return Err(naclac_lang::prelude::NaclacError::NotEnoughAccountKeys.err(0));
                };
                if !__ea.is_signer {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintSigner.err(0));
                }
                if __ea.address() != __NACLAC_EVENT_AUTHORITY.0 {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(0));
                }
                Ok(())
            }
        }
    };

    EventCpi {
        event_tag_bytes,
        items,
        dispatch_arm,
        receive_fns: event_cpi_receive_fns,
    }
}
