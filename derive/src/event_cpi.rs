//! `#[event_cpi]`: injects `event_authority` and `program` into an `Accounts`
//! struct. Must be an attribute macro above `#[derive(Accounts)]`, because
//! derive macros cannot add fields.

use {proc_macro::TokenStream, quote::quote, syn::parse_macro_input};

pub fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
    if let Some(err) = crate::common::diagnostics::reject_nonempty_attr(&attr, "event_cpi") {
        return err;
    }

    let item_struct = parse_macro_input!(item as syn::ItemStruct);

    let syn::Fields::Named(fields_named) = &item_struct.fields else {
        return syn::Error::new_spanned(
            &item_struct,
            "Naclac Error: #[event_cpi] must be applied to a struct with named fields.",
        )
        .to_compile_error()
        .into();
    };

    // Must appear above `#[derive(Accounts)]`, which consumes the struct first.
    if !naclac_syn::parser::derives(&item_struct.attrs, "Accounts") {
        return syn::Error::new_spanned(
            &item_struct.ident,
            "Naclac Error: #[event_cpi] must be written directly above #[derive(Accounts)] on \
             the same struct, so it can add the `event_authority` and `program` fields first.",
        )
        .to_compile_error()
        .into();
    }

    let attrs = &item_struct.attrs;
    let vis = &item_struct.vis;
    let struct_token = &item_struct.struct_token;
    let ident = &item_struct.ident;
    let generics = &item_struct.generics;
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    let mut existing_fields: Vec<&syn::Field> = fields_named.named.iter().collect();
    let ends_with_remaining = existing_fields.last().is_some_and(|field| {
        matches!(
            &field.ty,
            syn::Type::Path(type_path)
                if type_path.path.segments.last().is_some_and(|segment| segment.ident == "Remaining")
        )
    });
    let remaining_field: Vec<&syn::Field> = if ends_with_remaining {
        existing_fields.pop().into_iter().collect()
    } else {
        Vec::new()
    };

    // Must follow `#[derive(Accounts)]` so rustc accepts it as a derive helper.
    let expanded = quote! {
        #(#attrs)*
        #[__naclac_event_cpi]
        #vis #struct_token #ident #generics {
            #(#existing_fields,)*

            /// SAFETY: only its address (against the PDA derived from
            /// `b"__event_authority"`) is checked here; the CPI receiver
            /// validates `is_signer` once `invoke_signed` has marked it as
            /// one. Its data is never read.
            #[account(seeds = [b"__event_authority"], bump)]
            pub event_authority: naclac_lang::prelude::UncheckedAccount,
            /// SAFETY: only its address is checked; its data is never read.
            #[account(address = crate::ID)]
            pub program: naclac_lang::prelude::UncheckedAccount,
            #(#remaining_field,)*
        }

        impl #impl_generics naclac_lang::prelude::EventCpiAuthority for #ident #ty_generics #where_clause {
            fn event_authority(&self) -> &naclac_lang::prelude::UncheckedAccount {
                &self.event_authority
            }

            fn event_authority_bump(
                bumps: &<Self as naclac_lang::prelude::Bumps>::BumpsStruct,
            ) -> u8 {
                bumps.event_authority
            }
        }
    };

    expanded.into()
}
