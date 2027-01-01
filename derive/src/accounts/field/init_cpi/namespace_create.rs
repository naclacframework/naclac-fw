//! Creating an account through a builtin constraint namespace: the namespace
//! either derives the creation itself (`plugin_init`) or exposes
//! `AccountConstraintCreate`, which is called here with the payer and system
//! program.

use {
    super::{
        get_account_reference,
        plugin_init::{through_constraint, PluginInit},
        signer_seeds::payer_signer_seeds_tokens,
        InitCtx,
    },
    crate::accounts::field::{
        builtin_namespaces::{self, creation, Create, CreatedBy, Namespace},
        checks::plugin_args_tokens,
    },
    proc_macro2::{Ident, TokenStream},
    quote::{format_ident, quote},
};

pub(super) fn tokens(ctx: &InitCtx, namespace: &Namespace, create: &Create) -> TokenStream {
    let field = ctx.field;
    let all_fields = ctx.all_fields;
    let payer_ref = &ctx.payer_ref;
    let signer_seeds_logic = &ctx.signer_seeds_logic;
    let system_program_idx = ctx.system_program_idx;

    if let Some(space) = &ctx.init_config.space {
        let message = format!(
            "Naclac Error: `space` on `{}` is never read: `{}` sets the size of the account it \
             creates. Remove it.",
            field.ident, namespace.name
        );
        return syn::Error::new_spanned(space, message).to_compile_error();
    }

    let written = builtin_namespaces::written(field, namespace);
    if let Some(err) = builtin_namespaces::first_missing(create.required, &written, field) {
        return err;
    }
    let mut filled_values: Vec<(Ident, syn::Expr)> = Vec::new();
    let mut token_program = None;
    for filled in create.filled {
        match builtin_namespaces::resolve_filled(filled, field, all_fields) {
            Ok(idx) => {
                if filled.key == builtin_namespaces::TOKEN_PROGRAM_KEY {
                    token_program = Some(idx);
                }
                filled_values.push((
                    format_ident!("{}", filled.key),
                    syn::parse_quote! { accounts[#idx] },
                ));
            }
            Err(err) => return err,
        }
    }
    let path = builtin_namespaces::path_tokens(namespace);

    if create.by == CreatedBy::Derive {
        let mut members = written;
        members.extend(filled_values.iter().map(|(key, value)| (key, value)));
        let extended = token_program
            .and_then(|index| creation::with_extensions(namespace, field, all_fields, index));
        let creation = match extended {
            Some(Ok(creation)) => creation,
            Some(Err(err)) => return err,
            None => through_constraint(&path, &members, field, all_fields),
        };
        let init = PluginInit {
            creation,
            payer_ref,
            signer_seeds_logic,
            create_signer_seeds_logic: &ctx.create_signer_seeds_logic,
            system_program_idx,
        };
        return init.tokens(field);
    }

    let idx = field.index;

    let existence_check = if field.is_init_if_needed {
        quote! {}
    } else {
        quote! {
            if !info.data_is_empty()? {
                return Err(naclac_lang::prelude::NaclacError::AccountAlreadyInitialized.err(#idx));
            }
        }
    };
    if field.extra_accounts.is_some() && !field.is_init_if_needed {
        if let Some(message) = create.extra_accounts {
            return syn::Error::new_spanned(&field.ident, message).to_compile_error();
        }
    }

    let extra_accounts_tokens = match &field.extra_accounts {
        Some(extra_array) => {
            let refs: Vec<TokenStream> = extra_array
                .elems
                .iter()
                .map(|expr| {
                    let account_ref = get_account_reference(expr, all_fields);
                    quote! {
                        // SAFETY: the fields are still being loaded, so nothing refers to their data.
                        unsafe {
                            naclac_lang::prelude::CpiHandle::new_lent(
                                naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(#account_ref),
                            )
                        }
                    }
                })
                .collect();
            quote! { ::core::option::Option::Some(&[#(#refs),*]) }
        }
        None => quote! { ::core::option::Option::None },
    };

    let (payer_seeds_logic, payer_seeds) =
        match ctx.payer_field.filter(|payer| payer.pda_seed.is_some()) {
            Some(payer) => (
                payer_signer_seeds_tokens(payer),
                quote! { __payer_signer_seeds },
            ),
            None => (quote! {}, quote! { &[] }),
        };

    if let Some(err) = builtin_namespaces::first_forbidden(create.forbidden, &written, field) {
        return err;
    }

    let mut members = written;
    members.extend(filled_values.iter().map(|(key, value)| (key, value)));
    let args = plugin_args_tokens(&path, &members, all_fields);
    let ty = &field.ty;
    let idempotent = field.is_init_if_needed;
    let mark_created = match crate::accounts::field::checks::created_flag(field) {
        Some(flag) => quote! { #flag = info.data_is_empty()?; },
        None => quote! {},
    };

    quote! {
        #existence_check
        #mark_created

        let __sys_info = naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(&accounts[#system_program_idx]);
        if (&__sys_info).address() != naclac_lang::prelude::SYSTEM_PROGRAM_ID {
            return Err(naclac_lang::prelude::NaclacError::ProgramIdMismatch.err(#system_program_idx));
        }

        #payer_seeds_logic

        <#path::Constraint as naclac_lang::prelude::AccountConstraintCreate<#ty>>::create(
            &#args,
            naclac_lang::prelude::ConstraintCreation {
                account: naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(info),
                index: #idx,
                payer: naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(#payer_ref),
                system_program: __sys_info,
                idempotent: #idempotent,
                extra_accounts: #extra_accounts_tokens,
                payer_signer_seeds: #payer_seeds,
            },
        )?;
    }
}
