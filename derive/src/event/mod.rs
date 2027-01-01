//! `#[event]`: resolves the discriminator (default 8-byte hash or 1 to 8 bytes
//! from `discriminator = ..`) and emits per-layout event emission impls.

mod idl_build;

use {
    crate::common::derive_attrs::derive_attr_listing,
    idl_build::idl_build_event_impl,
    proc_macro::TokenStream,
    quote::quote,
    syn::{parse_macro_input, ItemStruct},
};

pub fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
    let args = match naclac_syn::discriminator::parse_macro_args(attr.into()) {
        Ok(args) => args,
        Err(err) => return err.to_compile_error().into(),
    };
    let ast = parse_macro_input!(item as ItemStruct);
    let struct_name = &ast.ident;
    let vis = &ast.vis;

    if let Some(error) = crate::type_classify::reserved_type_name_error(struct_name) {
        return error.to_compile_error().into();
    }

    if let Some(param) = ast.generics.params.first() {
        return syn::Error::new_spanned(
            param,
            "Naclac Error: `#[event]` takes no generic or lifetime parameters, as the IDL names \
             one concrete type. Write one event type per use.",
        )
        .to_compile_error()
        .into();
    }

    if matches!(ast.fields, syn::Fields::Unnamed(_)) {
        return syn::Error::new_spanned(
            struct_name,
            "Naclac Error: #[event] requires named fields.",
        )
        .to_compile_error()
        .into();
    }

    for field in ast.fields.iter() {
        let ty = &field.ty;
        if crate::type_classify::is_deprecated_pubkey(ty) {
            return syn::Error::new_spanned(
                ty,
                "Naclac Error: 'Pubkey' is deprecated in Solana v3; use 'Address'.",
            )
            .to_compile_error()
            .into();
        }
    }

    if let Some(error) = crate::type_classify::zc_view_field_error(
        ast.fields.iter(),
        "an #[event]",
        "Use a fixed-size array, FixedVec or FixedString.",
    ) {
        return error.to_compile_error().into();
    }

    let disc_bytes = naclac_syn::discriminator::resolve_discriminator(
        naclac_syn::discriminator::DiscriminatorKind::Event,
        &struct_name.to_string(),
        args.discriminator.as_deref(),
    );
    let disc_tokens = quote! { &[#(#disc_bytes),*] };

    // Emits all layouts behind `#[cfg(feature = "...")]` for the caller to pick one.
    let zero_copy_cfg = crate::common::cfg_gates::zero_copy();
    let borsh_cfg = crate::common::cfg_gates::borsh();
    let wincode_cfg = crate::common::cfg_gates::wincode();

    let idl_build_impl = idl_build_event_impl(struct_name, &ast.attrs, &ast.fields, &disc_bytes);

    if let Some(error) = crate::pod_struct_checks::repr_error(&ast.attrs, "a plain #[event]") {
        return error.to_compile_error().into();
    }

    let field_idents: Vec<_> = ast.fields.iter().map(|field| &field.ident).collect();
    let field_tys: Vec<_> = ast.fields.iter().map(|field| &field.ty).collect();
    let struct_attrs = &ast.attrs;
    let fields = &ast.fields;
    let struct_semi = matches!(fields, syn::Fields::Unit).then(|| quote! { ; });
    let user_derives = |name| derive_attr_listing(struct_attrs, name).is_some();
    let clone = (!user_derives("Clone")).then(|| quote! { core::clone::Clone, });
    let copy = (!user_derives("Copy")).then(|| quote! { core::marker::Copy, });
    let has_default = user_derives("Default");
    let heap_default = (!has_default).then(|| quote! { core::default::Default, });
    let debug = (!user_derives("Debug"))
        .then(|| quote! { #[cfg_attr(feature = "debug-mode", derive(Debug))] });
    let zero_copy_default = (!has_default).then(|| {
        quote! {
            #zero_copy_cfg
            impl Default for #struct_name {
                fn default() -> Self {
                    Self {
                        #( #field_idents: <#field_tys as naclac_lang::prelude::bytemuck::Zeroable>::zeroed(), )*
                    }
                }
            }
        }
    });
    let fixed_size = ast
        .fields
        .iter()
        .all(|field| crate::type_classify::is_fixed_size_scalar(&field.ty));
    let borsh_frame_len = if fixed_size {
        quote! { naclac_lang::event::fixed_frame_len::<#struct_name>() }
    } else {
        quote! { naclac_lang::cpi::STACK_DATA_LEN }
    };
    let disc_len = disc_bytes.len();
    let layout_checks =
        crate::pod_struct_checks::generate(struct_name, &ast.fields, &zero_copy_cfg);

    // `#[repr(C, packed)]` makes in-memory bytes match the wire layout for `emit` and `emit_cpi!`.
    let expanded = quote! {
        #zero_copy_cfg
        #debug
        #[derive(#clone #copy naclac_lang::prelude::Pod, naclac_lang::prelude::Zeroable)]
        #[bytemuck(crate = "naclac_lang::bytemuck")]
        #[repr(C, packed)]
        #(#struct_attrs)*
        #vis struct #struct_name #fields #struct_semi

        #layout_checks

        #zero_copy_cfg
        const _: () = if #disc_len + core::mem::size_of::<#struct_name>()
            > naclac_lang::cpi::STACK_DATA_LEN
        {
            panic!(
                "Naclac Error: this event is longer than 3072 bytes with its discriminator. \
                 Shorten its fields, or split it into smaller events."
            )
        };

        #zero_copy_default

        #zero_copy_cfg
        impl #struct_name {
            pub fn emit(&self) {
                let mut __frame = naclac_lang::event::EventFrame::<
                    { #disc_len + core::mem::size_of::<#struct_name>() },
                >::new();
                __frame.push(#disc_tokens);
                __frame.push(naclac_lang::prelude::bytemuck::bytes_of(self));
                naclac_lang::prelude::sol_log_data(&[__frame.finish()]);
            }
        }

        #zero_copy_cfg
        impl naclac_lang::prelude::EventCpiPayload for #struct_name {
            fn with_cpi_payload<R>(&self, tag: &[u8], send: impl FnOnce(&[u8]) -> R) -> R {
                let discriminator: &[u8] = #disc_tokens;
                let data = naclac_lang::prelude::bytemuck::bytes_of(self);
                naclac_lang::event::with_concat::<
                    {
                        naclac_lang::event::MAX_EVENT_CPI_TAG_LEN
                            + #disc_len
                            + core::mem::size_of::<#struct_name>()
                    },
                    _,
                >(&[tag, discriminator, data], send)
            }
        }

        #borsh_cfg
        #[derive(#clone #heap_default naclac_lang::prelude::BorshSerialize)]
        #debug
        #[borsh(crate = "naclac_lang::prelude::borsh")]
        #ast

        #borsh_cfg
        impl #struct_name {
            pub fn emit(&self) {
                naclac_lang::event::emit_event::<{ #borsh_frame_len }, _>(self, #disc_tokens);
            }
        }

        #borsh_cfg
        impl naclac_lang::prelude::EventCpiPayload for #struct_name {
            fn with_cpi_payload<R>(&self, tag: &[u8], send: impl FnOnce(&[u8]) -> R) -> R {
                naclac_lang::event::with_event_frame::<{ #borsh_frame_len }, _, _>(
                    tag,
                    #disc_tokens,
                    self,
                    send,
                )
            }
        }

        #wincode_cfg
        #[derive(#clone #heap_default naclac_lang::prelude::SchemaWrite)]
        #debug
        #[wincode(crate = "naclac_lang::prelude::wincode")]
        #ast

        #wincode_cfg
        impl #struct_name {
            pub fn emit(&self) {
                naclac_lang::event::emit_event::<
                    { naclac_lang::event::frame_len::<#struct_name>() },
                    _,
                >(self, #disc_tokens);
            }
        }

        #wincode_cfg
        impl naclac_lang::prelude::EventCpiPayload for #struct_name {
            fn with_cpi_payload<R>(&self, tag: &[u8], send: impl FnOnce(&[u8]) -> R) -> R {
                naclac_lang::event::with_event_frame::<
                    { naclac_lang::event::frame_len::<#struct_name>() },
                    _,
                    _,
                >(tag, #disc_tokens, self, send)
            }
        }

        #idl_build_impl
    };

    TokenStream::from(expanded)
}
