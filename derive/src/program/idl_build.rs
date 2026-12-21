//! `idl-build` assembler for `#[program]`: emits `pub fn __naclac_print_idl()`
//! under `#[cfg(feature = "idl-build")]`, and an empty stub otherwise.

use quote::quote;

#[cfg(feature = "idl-build")]
pub(super) struct IdlBuildIx {
    pub(super) name: syn::Ident,
    pub(super) docs: Vec<String>,
    pub(super) disc: Vec<u8>,
    pub(super) ctx_struct: syn::Path,
    pub(super) arg_names: Vec<syn::Ident>,
    pub(super) arg_types: Vec<syn::Type>,
    pub(super) return_ty: Option<syn::Type>,
}

/// Emits `pub fn __naclac_print_idl()` collecting `naclac_idl::registry`
/// entries, instruction accounts/args/returns, and seed constants. Gated with
/// `#[cfg(feature = "idl-build")]` because proc macros lack `CARGO_FEATURE_*`.
#[cfg(feature = "idl-build")]
pub(super) fn build_idl_assembler(ixs: &[IdlBuildIx]) -> proc_macro2::TokenStream {
    let idl = quote! { naclac_lang::naclac_idl };

    let mut ix_tokens = Vec::new();

    for ix in ixs {
        let ix_name_str = ix.name.to_string();
        let ix_docs = &ix.docs;
        let ctx_struct = &ix.ctx_struct;
        let disc = &ix.disc;

        let mut arg_field_tokens = Vec::new();
        let mut chase_calls = Vec::new();
        for (arg_name, arg_ty) in ix.arg_names.iter().zip(ix.arg_types.iter()) {
            let arg_name_str = naclac_syn::parser::idl_name(&arg_name.to_string());
            arg_field_tokens.push(quote! {
                #idl::IdlField {
                    name: #arg_name_str.into(),
                    docs: vec![],
                    ty: <#arg_ty as #idl::idl_type::NaclacIdlType>::idl_type(),
                    slots: <#arg_ty as #idl::idl_type::NaclacIdlType>::slots(),
                    max_len: <#arg_ty as #idl::idl_type::NaclacIdlType>::max_len(),
                }
            });
            chase_calls.push(quote! {
                <#arg_ty as #idl::idl_type::NaclacIdlType>::chase(&mut __defined_types);
            });
        }

        let (returns_tokens, returns_slots_tokens) = match &ix.return_ty {
            Some(return_ty) => {
                chase_calls.push(quote! {
                    <#return_ty as #idl::idl_type::NaclacIdlType>::chase(&mut __defined_types);
                });
                (
                    quote! { Some(<#return_ty as #idl::idl_type::NaclacIdlType>::idl_type()) },
                    quote! { <#return_ty as #idl::idl_type::NaclacIdlType>::slots() },
                )
            }
            None => (quote! { None }, quote! { None }),
        };

        ix_tokens.push(quote! {
            {
                #(#chase_calls)*
                let __built_accounts = #ctx_struct::__naclac_idl_accounts();
                for __built in &__built_accounts {
                    __seed_constants.extend(__built.seed_constants());
                }
                #idl::IdlInstruction {
                    name: #ix_name_str.into(),
                    docs: vec![#(#ix_docs.into()),*],
                    discriminator: vec![#(#disc),*],
                    accounts: __built_accounts
                        .into_iter()
                        .map(|a| a.resolve(&__account_types))
                        .collect(),
                    args: vec![#(#arg_field_tokens),*],
                    returns: #returns_tokens,
                    returns_slots: #returns_slots_tokens,
                }
            }
        });
    }

    quote! {
        #[cfg(feature = "idl-build")]
        pub fn __naclac_print_idl() {
            let #idl::registry::Collected {
                account_types: __account_types,
                account_discriminators: __account_discs,
                defined_types: mut __defined_types,
                events: __events,
                errors: __errors,
                constants: mut __constants,
            } = #idl::registry::collect();
            let mut __seed_constants: naclac_lang::prelude::Vec<#idl::IdlConstant> = vec![];

            let __instructions: naclac_lang::prelude::Vec<#idl::IdlInstruction> =
                vec![#(#ix_tokens),*];

            let __accounts: naclac_lang::prelude::Vec<#idl::IdlAccountStruct> = __account_types
                .iter()
                .filter_map(|(name, ty)| {
                    let #idl::IdlTypeDef::Struct { fields, docs } = ty else {
                        return None;
                    };
                    let Some(discriminator) = __account_discs.get(name) else {
                        panic!("Naclac Error: the IDL account `{}` has no discriminator.", name);
                    };
                    Some(#idl::IdlAccountStruct {
                        name: name.clone(),
                        docs: docs.clone(),
                        discriminator: discriminator.clone(),
                        ty: #idl::IdlTypeStruct {
                            kind: "struct".into(),
                            fields: fields.clone(),
                        },
                    })
                })
                .collect();

            let __defined_types_list: naclac_lang::prelude::Vec<#idl::IdlType> = __defined_types
                .iter()
                .map(|(name, ty)| #idl::IdlType {
                    name: name.clone(),
                    docs: match ty {
                        #idl::IdlTypeDef::Struct { docs, .. } | #idl::IdlTypeDef::Enum { docs, .. } => docs.clone(),
                    },
                    ty: ty.clone(),
                })
                .collect();

            let __pdas = #idl::pda_defs::pda_defs(&__instructions);

            for __seed_constant in __seed_constants {
                if !__constants.iter().any(|c| c.name == __seed_constant.name) {
                    __constants.push(__seed_constant);
                }
            }

            #[cfg(feature = "bytemuck")]
            let __serialization = #idl::Serialization::Bytemuck;
            #[cfg(feature = "borsh")]
            let __serialization = #idl::Serialization::Borsh;
            #[cfg(feature = "wincode")]
            let __serialization = #idl::Serialization::Wincode;

            let mut __idl = #idl::Idl {
                address: naclac_lang::prelude::base58::encode_address_to_string(
                    &naclac_lang::prelude::ToAddress::address(&crate::ID),
                ),
                metadata: #idl::IdlMetadata {
                    name: env!("CARGO_PKG_NAME").into(),
                    version: env!("CARGO_PKG_VERSION").into(),
                    description: concat!(env!("CARGO_PKG_NAME"), " — Generated by Naclac Framework").into(),
                    serialization: __serialization,
                },
                instructions: __instructions,
                accounts: __accounts,
                events: __events,
                errors: __errors,
                constants: __constants,
                defined_types: __defined_types_list,
                pdas: __pdas,
                event_cpi_tag: if crate::__NACLAC_EVENT_CPI_IN_USE {
                    Some(crate::__NACLAC_EVENT_DISPATCH_TAG.to_vec())
                } else {
                    None
                },
            };

            __idl.canonicalize();

            extern crate std;
            std::println!("{}", #idl::serde_json::to_string_pretty(&__idl).unwrap());
        }
    }
}

#[cfg(not(feature = "idl-build"))]
pub(super) struct IdlBuildIx;

#[cfg(not(feature = "idl-build"))]
pub(super) fn build_idl_assembler(_ixs: &[IdlBuildIx]) -> proc_macro2::TokenStream {
    quote! {}
}
