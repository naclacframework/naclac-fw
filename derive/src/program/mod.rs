//! `#[program]`: instruction dispatcher and module router. Resolves
//! discriminators, expands public handlers, wires event-CPI receive handling,
//! and emits entrypoints plus optional `idl-build` output.

mod discriminators;
mod entry;
mod event_cpi;
mod handler;
mod idl_build;
mod return_data;
mod runtime_support;

use {
    entry::{program_tokens, ProgramParts},
    handler::{Collected, ProgramCtx},
    proc_macro::TokenStream,
    syn::{parse_macro_input, Item, ItemMod},
};

/// Expands `#[program]`. Dispatches public functions by discriminator across
/// the calling crate's layout (`bytemuck`, `wincode`, `borsh`) and runtime
/// (`solana`, `pinocchio`). Program crates must be `#![no_std]`.
pub fn expand(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let module = parse_macro_input!(item as ItemMod);
    let mod_name = &module.ident;
    let mod_vis = &module.vis;

    let Some((_, content_items)) = &module.content else {
        return syn::Error::new_spanned(
            &module.ident,
            "Naclac Error: #[program] requires a module body with items.",
        )
        .to_compile_error()
        .into();
    };

    let discriminators = match discriminators::resolve(content_items) {
        Ok(resolved) => resolved,
        Err(errors) => return errors.into(),
    };
    let ctx = ProgramCtx {
        mod_name,
        ix_disc_len: discriminators.len,
        ix_disc_by_name: &discriminators.by_name,
    };

    let mut out = Collected::default();
    let mut processed_content_items = Vec::new();
    for item in content_items {
        let Item::Fn(func) = item else {
            processed_content_items.push(item.clone());
            continue;
        };
        let mut new_func = func.clone();
        if matches!(func.vis, syn::Visibility::Public(_)) {
            if let Err(err) = handler::expand(func, &mut new_func, &ctx, &mut out) {
                return err.to_compile_error().into();
            }
            processed_content_items.append(&mut out.items);
        }
        processed_content_items.push(Item::Fn(new_func));
    }

    let event_cpi = event_cpi::expand(&ctx, &out.event_cpi_ctx_structs);
    processed_content_items.extend(event_cpi.items);
    let handler_ctx_structs = &out.event_cpi_ctx_structs;
    processed_content_items.push(syn::parse_quote! {
        #[cfg(not(feature = "solana"))]
        pub(super) const __NACLAC_LOOKUP_SLOTS: usize = naclac_lang::prelude::max_lookup_slots(&[
            #(<#handler_ctx_structs>::LOOKUP_SLOTS),*
        ]);
    });
    out.dispatch_arms.push(event_cpi.dispatch_arm);

    program_tokens(ProgramParts {
        mod_vis,
        mod_name,
        processed_content_items: &processed_content_items,
        ix_disc_len: discriminators.len,
        dispatch_arms: &out.dispatch_arms,
        idl_build_ixs: &out.idl_build_ixs,
        event_tag_bytes: &event_cpi.event_tag_bytes,
        event_cpi_receive_fns: &event_cpi.receive_fns,
    })
    .into()
}
