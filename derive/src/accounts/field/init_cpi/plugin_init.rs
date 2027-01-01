//! Creating an account the derive asks the system program for and a namespace
//! initializes. The namespace's `Creation` says with what owner and space.

use {
    crate::accounts::field::{checks::plugin_args_tokens, parser::ParsedField},
    proc_macro2::{Ident, TokenStream},
    quote::quote,
};

/// What a namespace decides about the creation of an account.
pub(crate) struct Creation {
    /// Statements the other members rely on.
    pub bindings: TokenStream,
    /// The program that owns the account, as a `Result` of an address.
    pub owner: TokenStream,
    /// The length the account is created with.
    pub space: TokenStream,
    /// The length the rent is paid for, when the account grows after it is created.
    pub rent_space: Option<TokenStream>,
    /// Statements that initialize the created account.
    pub initialize: TokenStream,
}

/// The creation through the namespace's `AccountConstraintInit`.
pub(super) fn through_constraint(
    namespace: &TokenStream,
    members: &[(&Ident, &syn::Expr)],
    field: &ParsedField,
    all_fields: &[ParsedField],
) -> Creation {
    let idx = field.index;
    let ty = &field.ty;
    let args = plugin_args_tokens(namespace, members, all_fields);
    let init = quote! {
        <#namespace::Constraint as naclac_lang::prelude::AccountConstraintInit<#ty>>
    };
    Creation {
        bindings: quote! { let __init_args = #args; },
        owner: quote! { #init::owner(&__init_args) },
        // SAFETY: the fields are still being loaded, so nothing refers to their data.
        space: quote! { unsafe { #init::space(&__init_args) }.map_err(|e| e.err(#idx))? },
        rent_space: None,
        initialize: quote! { #init::initialize(info, #idx, &__init_args, __signer_seeds)?; },
    }
}

pub(super) struct PluginInit<'a> {
    pub(super) creation: Creation,
    pub(super) payer_ref: &'a TokenStream,
    pub(super) signer_seeds_logic: &'a TokenStream,
    pub(super) create_signer_seeds_logic: &'a TokenStream,
    pub(super) system_program_idx: usize,
}

impl PluginInit<'_> {
    /// Creates `field`'s account if empty.
    /// `owner` errors map to the field's index; CPI errors keep their codes.
    pub(super) fn tokens(&self, field: &ParsedField) -> TokenStream {
        let PluginInit {
            creation,
            payer_ref,
            signer_seeds_logic,
            create_signer_seeds_logic,
            system_program_idx,
        } = self;
        let idx = field.index;
        let Creation {
            bindings,
            owner,
            space,
            rent_space,
            initialize,
        } = creation;
        let rent_space = match rent_space {
            Some(rent_space) => quote! { #rent_space },
            None => quote! { __space },
        };
        let existence_check = if field.is_init_if_needed {
            quote! {}
        } else {
            quote! {
                if !info.data_is_empty()? {
                    return Err(naclac_lang::prelude::NaclacError::AccountAlreadyInitialized.err(#idx));
                }
            }
        };
        let create_call_solana = super::create_call(
            field,
            quote! { naclac_lang::prelude::system_program::create_account_signed },
            quote! { naclac_lang::prelude::system_program::create_account_signed_unchecked },
            quote! {
                naclac_lang::prelude::CpiHandleMut::new(__payer_info),
                naclac_lang::prelude::CpiHandleMut::new(*info),
                naclac_lang::prelude::CpiHandle::new(*__sys_info),
                lamports,
                __space as u64,
                &__owner,
                create_signer_seeds,
            },
        );
        let create_call_pinocchio = super::create_call(
            field,
            quote! { naclac_lang::prelude::system_program::create_account_checked_for_init },
            quote! { naclac_lang::prelude::system_program::create_account_unchecked_for_init },
            quote! {
                &__payer_info.view,
                &info.view,
                __lamports,
                __space as u64,
                &__owner,
                create_signer_seeds,
            },
        );

        let mark_created = super::mark_created(field);
        quote! {
            #existence_check
            if info.data_is_empty()? {
                #mark_created
                #signer_seeds_logic
                #create_signer_seeds_logic

                let __sys_info = &accounts[#system_program_idx];
                if (__sys_info).address() != naclac_lang::prelude::SYSTEM_PROGRAM_ID {
                    return Err(naclac_lang::prelude::NaclacError::ProgramIdMismatch.err(#system_program_idx));
                }

                #bindings
                let __owner = #owner.map_err(|e| e.err(#idx))?;
                let __space = #space;
                let __payer_info = naclac_lang::prelude::ToUncheckedAccount::to_unchecked_account(#payer_ref);

                #[cfg(feature = "solana")]
                {
                    let lamports = __naclac_rent.minimum_balance(#rent_space)?;
                    #create_call_solana
                }
                #[cfg(not(feature = "solana"))]
                {
                    let __lamports = __naclac_rent.minimum_balance(#rent_space)?;
                    #create_call_pinocchio
                }

                #initialize
            }
        }
    }
}
