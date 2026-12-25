//! The per-field code in `load_and_validate`: for each declared account, its
//! header checks, `init` CPI, loader call and constraint checks, ordered so a
//! field that another field's constraint reads is loaded first.

use {
    crate::accounts::field::{checks, init_cpi, parser},
    proc_macro2::TokenStream,
    quote::quote,
};

/// One loader block per field, in `load_order` (indices into `fields`).
pub(super) fn build(
    fields: &[parser::ParsedField],
    instruction_args: &[syn::Ident],
    load_order: &[usize],
) -> Vec<TokenStream> {
    let runtime_names = checks::runtime_names(fields, instruction_args);
    let loaders: Vec<TokenStream> = fields
        .iter()
        .map(|field| field_loader(field, fields, &runtime_names))
        .collect();
    load_order.iter().map(|&i| loaders[i].clone()).collect()
}

fn field_loader(
    field: &parser::ParsedField,
    fields: &[parser::ParsedField],
    runtime_names: &[String],
) -> TokenStream {
    let field_name = &field.ident;
    let ty = &field.ty;
    let idx = field.index;
    // Embed attribute parse errors here instead of returning early so sibling
    // fields and impls still expand.
    let (metadata_checks, constraint_checks) = if let Some(err) = &field.parse_error {
        (err.to_compile_error(), quote! {})
    } else {
        checks::generate_security_checks(field, fields, runtime_names)
    };
    // Type-level SAFETY check that also catches aliases of `UncheckedAccount`.
    let metadata_checks = if field.parse_error.is_none() && !field.has_safety_doc {
        let msg = "Naclac Error: this field's type gets no automatic validation (like \
                   `UncheckedAccount`). Add a `/// SAFETY: ...` doc comment above the field \
                   explaining why that is safe.";
        quote! {
            const _: () = assert!(!<#ty as naclac_lang::prelude::NaclacAccount>::UNCHECKED, #msg);
            #metadata_checks
        }
    } else {
        metadata_checks
    };
    let metadata_checks = if field.parse_error.is_some() {
        metadata_checks
    } else if crate::type_classify::migration_types(ty).is_some() {
        let migration = crate::type_classify::unboxed(ty);
        quote! {
            const _: () = <#migration>::VALID_TYPES;
            #metadata_checks
        }
    } else {
        let msg = "Naclac Error: this field's type is an alias of `Migration`. Write \
                   `Migration<Old, New>` in the field itself, so its resize and checks are added.";
        quote! {
            const _: () = assert!(!<#ty as naclac_lang::prelude::NaclacAccount>::MIGRATES, #msg);
            #metadata_checks
        }
    };
    let init_logic = if field.parse_error.is_some() {
        quote! {}
    } else {
        init_cpi::generate_init_cpi(field, fields)
    };

    let load_call = if field.is_alias {
        quote! {
            // SAFETY: `unsafe(alias)` on the field is the author's promise to uphold this.
            unsafe { <#ty as naclac_lang::prelude::NaclacAccount>::try_from_alias(info, #idx) }?
        }
    } else if field.is_mut {
        quote! { <#ty as naclac_lang::prelude::NaclacAccount>::try_from_mut(info, #idx)? }
    } else {
        quote! { <#ty as naclac_lang::prelude::NaclacAccount>::try_from(info, #idx)? }
    };
    // Plain `Signer` relies on the pinocchio declared-account walk's `IS_SIGNER` check.
    let is_plain_signer = matches!(
        ty,
        syn::Type::Path(type_path)
            if type_path.qself.is_none()
                && type_path.path.segments.last().is_some_and(|segment| {
                    segment.ident == "Signer" && segment.arguments.is_empty()
                })
    );
    let load_expr = if is_plain_signer {
        quote! {{
            const _: () = assert!(
                <#ty as naclac_lang::prelude::NaclacAccount>::IS_SIGNER,
                "Naclac Error: a signer slot built without a signer check must be a type with IS_SIGNER."
            );
            #[cfg(not(feature = "solana"))]
            // SAFETY: the declared-account walk rejected this slot
            // unless its account is a signer.
            let __loaded = unsafe { <#ty>::from_verified_signer(info) };
            #[cfg(feature = "solana")]
            let __loaded = #load_call;
            __loaded
        }}
    } else {
        load_call
    };
    // `Option<T>` uses `*program_id` as the absent sentinel; skip checks when absent.
    if field.is_optional && field.pda_seed.is_some() {
        let bump_var = quote::format_ident!("__bump_{}", field_name);
        quote! {
            let info = &__views[#idx];
            let (mut #field_name, #bump_var) = if naclac_lang::prelude::ToAddress::address(info) == *program_id {
                (None, None)
            } else {
                #metadata_checks
                #init_logic
                let #field_name = #load_expr;
                #constraint_checks
                (Some(#field_name), Some(#bump_var))
            };
        }
    } else if field.is_optional {
        quote! {
            let info = &__views[#idx];
            let mut #field_name = if naclac_lang::prelude::ToAddress::address(info) == *program_id {
                None
            } else {
                #metadata_checks
                #init_logic
                let #field_name = #load_expr;
                #constraint_checks
                Some(#field_name)
            };
        }
    } else {
        quote! {
            let info = &__views[#idx];
            #metadata_checks
            #init_logic
            let mut #field_name = #load_expr;
            #constraint_checks
        }
    }
}
