//! The per-field code in `load_and_validate`: for each declared account, its
//! header checks, `init` CPI, loader call and constraint checks, ordered so a
//! field that another field's constraint reads is loaded first.

use {
    crate::accounts::field::{checks, init_cpi, parser},
    proc_macro2::TokenStream,
    quote::quote,
};

/// The code of one step of `load_and_validate`: `binding` receives what `body` returns. When
/// `body` fails, the accounts in `held` are forgotten and the error is returned.
pub(super) fn guarded_step(
    binding: TokenStream,
    body: TokenStream,
    held: &[&syn::Ident],
) -> TokenStream {
    quote! {
        let __step = naclac_lang::prelude::load_step(|| { #body });
        let #binding = match __step {
            Ok(__loaded) => __loaded,
            Err(__error) => {
                #(let _ = ::core::mem::ManuallyDrop::new(#held);)*
                return Err(__error);
            }
        };
    }
}

/// The end of `load_and_validate`: runs `checks` on the built struct `__me` and returns it with
/// `bumps`, forgetting it when either fails.
pub(super) fn checked_result(checks: TokenStream, bumps: &TokenStream) -> TokenStream {
    quote! {
        let __checked = naclac_lang::prelude::load_step(|| {
            #checks
            Ok(#bumps)
        });
        match __checked {
            Ok(__bumps) => Ok((__me, __bumps)),
            Err(__error) => {
                let _ = ::core::mem::ManuallyDrop::new(__me);
                Err(__error)
            }
        }
    }
}

/// One loader block per field, in `load_order` (indices into `fields`).
pub(super) fn build(
    fields: &[parser::ParsedField],
    instruction_args: &[syn::Ident],
    load_order: &[usize],
) -> Vec<TokenStream> {
    let runtime_names = checks::runtime_names(fields, instruction_args);
    let mut held = Vec::new();
    load_order
        .iter()
        .map(|&i| {
            let (binding, body) = field_loader(&fields[i], fields, &runtime_names);
            let step = guarded_step(binding, body, &held);
            held.push(&fields[i].ident);
            step
        })
        .collect()
}

/// The `(binding, body)` of a field's `guarded_step`: the body loads and checks the account, and
/// returns it with its bump when it has seeds.
fn field_loader(
    field: &parser::ParsedField,
    fields: &[parser::ParsedField],
    runtime_names: &[String],
) -> (TokenStream, TokenStream) {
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
    let bump_var = quote::format_ident!("__bump_{}", field_name);
    // `Option<T>` uses `*program_id` as the absent sentinel; skip checks when absent.
    if field.is_optional && field.pda_seed.is_some() {
        let body = quote! {
            let info = &__views[#idx];
            Ok(if naclac_lang::prelude::ToAddress::address(info) == *program_id {
                (None, None)
            } else {
                #metadata_checks
                #init_logic
                let #field_name = #load_expr;
                #constraint_checks
                (Some(#field_name), Some(#bump_var))
            })
        };
        (quote! { (mut #field_name, #bump_var) }, body)
    } else if field.is_optional {
        let body = quote! {
            let info = &__views[#idx];
            Ok(if naclac_lang::prelude::ToAddress::address(info) == *program_id {
                None
            } else {
                #metadata_checks
                #init_logic
                let #field_name = #load_expr;
                #constraint_checks
                Some(#field_name)
            })
        };
        (quote! { mut #field_name }, body)
    } else {
        let (binding, loaded) = if field.pda_seed.is_some() {
            (
                quote! { (mut #field_name, #bump_var) },
                quote! { (#field_name, #bump_var) },
            )
        } else {
            (quote! { mut #field_name }, quote! { #field_name })
        };
        let body = quote! {
            let info = &__views[#idx];
            #metadata_checks
            #init_logic
            let mut #field_name = #load_expr;
            #constraint_checks
            Ok(#loaded)
        };
        (binding, body)
    }
}
