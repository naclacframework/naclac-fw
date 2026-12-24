//! `#[derive(Accounts)]`: parses an Accounts struct and assembles per-layout
//! variants plus shared `Bumps`, `LoadableAccounts`, pinocchio loader,
//! `teardown`, `account_metas`, and optional `idl-build` output.

mod account_metas;
mod bumps;
pub(crate) mod field;
mod field_loaders;
mod idl_build;
mod ix_args;
mod layout;
mod loadable;
mod pinocchio;
mod remaining;
mod signer;
mod signer_helpers;
mod stack_guard;
mod teardown;
mod variant;

use {
    crate::{
        accounts::field::{checks, load_order, parser, realloc},
        type_classify,
    },
    bumps::Bumps,
    ix_args::InstructionArgs,
    layout::Layout,
    proc_macro::TokenStream,
    proc_macro2::TokenStream as TokenStream2,
    quote::quote,
    remaining::RemainingField,
    syn::{parse_macro_input, Data, DeriveInput, Fields},
    variant::{Variant, Variants},
};

struct Shared<'a> {
    struct_name: &'a syn::Ident,
    generics: &'a syn::Generics,
    fields: &'a [parser::ParsedField],
    remaining: Option<&'a RemainingField>,
    bumps: &'a Bumps,
    relational_checks: Vec<TokenStream2>,
}

impl Shared<'_> {
    fn struct_instantiation(&self) -> Vec<TokenStream2> {
        self.fields
            .iter()
            .map(|field| &field.ident)
            .chain(self.remaining.map(|remaining| &remaining.ident))
            .map(|field_name| quote! { #field_name })
            .collect()
    }

    /// The end of `load_and_validate`, once `__me` has passed every check: grows the `realloc`
    /// fields and returns `__me` with its bumps.
    fn loaded_result(&self) -> TokenStream2 {
        let bumps = &self.bumps.instantiation;
        let grow_logic =
            realloc::generate_grow_logic(self.fields, &quote! { __me }, &quote! { __bumps });
        if grow_logic.is_empty() {
            return quote! { Ok((__me, #bumps)) };
        }
        quote! {
            let __bumps = #bumps;
            #(#grow_logic)*
            Ok((__me, __bumps))
        }
    }
}

const PUBKEY_DEPRECATED: &str = "Naclac Error: 'Pubkey' is deprecated in Solana v3; use 'Address'.";

/// Expands `#[derive(Accounts)]`, emitting each layout behind
/// `#[cfg(feature = "...")]` for the calling crate's compiler to select.
pub fn expand_derive_accounts(item: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(item as DeriveInput);
    let struct_name = &ast.ident;

    let fields_named = match &ast.data {
        Data::Struct(data_struct) => match &data_struct.fields {
            Fields::Named(fields_named) => fields_named,
            _ => {
                return syn::Error::new_spanned(
                    struct_name,
                    "Naclac Error: #[derive(Accounts)] must have named fields.",
                )
                .to_compile_error()
                .into();
            }
        },
        _ => {
            return syn::Error::new_spanned(
                struct_name,
                "Naclac Error: #[derive(Accounts)] can only be used on structs.",
            )
            .to_compile_error()
            .into();
        }
    };

    if let Some(param) = ast.generics.params.first() {
        return syn::Error::new_spanned(
            param,
            "Naclac Error: an Accounts struct takes no generic or lifetime parameters; its \
             account types need none. Remove them.",
        )
        .to_compile_error()
        .into();
    }

    for field in &fields_named.named {
        let ty = &field.ty;
        if type_classify::is_deprecated_pubkey(ty) {
            return syn::Error::new_spanned(ty, PUBKEY_DEPRECATED)
                .to_compile_error()
                .into();
        }
    }

    let (declared_fields_named, remaining_field) = match remaining::split(fields_named) {
        Ok(split) => split,
        Err(err) => return err.to_compile_error().into(),
    };
    let fields_named = &declared_fields_named;

    let parsed_fields = match parser::parse_struct_fields(fields_named) {
        Ok(fields) => fields,
        Err(err) => return err.to_compile_error().into(),
    };
    let args = InstructionArgs::parse(&ast.attrs);

    for ty in &args.types {
        if type_classify::is_deprecated_pubkey(ty) {
            return syn::Error::new_spanned(ty, PUBKEY_DEPRECATED)
                .to_compile_error()
                .into();
        }
    }

    let load_order = match load_order::load_order(&parsed_fields) {
        Ok(order) => order,
        Err(err) => return err.to_compile_error().into(),
    };

    let variants = Variants {
        zero_copy: Variant::build(Layout::ZeroCopy, &parsed_fields, &args, &load_order),
        borsh: Variant::build(Layout::Borsh, &parsed_fields, &args, &load_order),
        wincode: Variant::build(Layout::Wincode, &parsed_fields, &args, &load_order),
    };

    let bumps = bumps::build(struct_name, &parsed_fields);
    let shared = Shared {
        struct_name,
        generics: &ast.generics,
        fields: &parsed_fields,
        remaining: remaining_field.as_ref(),
        bumps: &bumps,
        relational_checks: checks::generate_relational_checks(&parsed_fields, quote! { __me }),
    };

    let (impl_generics, ty_generics, where_clause) = ast.generics.split_for_impl();
    let bumps_struct_name = &bumps.struct_name;
    let bumps_struct_def = &bumps.struct_def;
    let declared_count_guard = loadable::declared_count_guard(parsed_fields.len());
    let lookup_slots = remaining::lookup_slots_expr(&shared);
    let remaining_guards = remaining::guards(&shared);
    let mut_mask_body = loadable::mut_mask_body(&shared);
    let unique_mask_body = loadable::unique_mask_body(&shared);
    let field_index_consts = loadable::field_index_consts(&shared);
    let pinocchio_fns = pinocchio::load_and_validate_fns(&shared, &variants);
    let teardown_fn = teardown::teardown_fn(&parsed_fields, &bumps, &variants);
    let loadable_impls = loadable::loadable_impls(&shared, &variants);
    let account_helper_impls = account_metas::account_helper_impls(&shared);
    let signer_helper_fns = signer_helpers::signer_helpers(&parsed_fields, &args);

    let zc_size_guard_consts = &variants.zero_copy.size_guard_consts;
    let borsh_size_guard_consts = &variants.borsh.size_guard_consts;
    let wincode_size_guard_consts = &variants.wincode.size_guard_consts;

    let idl_build_accounts_tokens = idl_build::idl_build_accounts_impl(
        struct_name,
        &parsed_fields,
        fields_named,
        remaining_field.as_ref(),
        &args.names,
    );

    let needs_event_cpi = ast
        .attrs
        .iter()
        .any(|attr| attr.path().is_ident("__naclac_event_cpi"));

    let expanded = quote! {
        #bumps_struct_def

        impl #impl_generics naclac_lang::prelude::EventCpiAccounts for #struct_name #ty_generics #where_clause {
            const NEEDS_EVENT_CPI: bool = #needs_event_cpi;
        }

        #account_helper_impls

        impl #impl_generics naclac_lang::prelude::Bumps for #struct_name #ty_generics #where_clause {
            type BumpsStruct = #bumps_struct_name;
        }

        impl #impl_generics #struct_name #ty_generics #where_clause {
            pub const LOOKUP_SLOTS: usize = #lookup_slots;
            pub const MUT_MASK: [u64; 4] = #mut_mask_body;
            pub const UNIQUE_MASK: [u64; 4] = #unique_mask_body;
            #field_index_consts
            #pinocchio_fns
            #teardown_fn
            #signer_helper_fns
        }

        #declared_count_guard
        #remaining_guards
        #zc_size_guard_consts
        #borsh_size_guard_consts
        #wincode_size_guard_consts

        #loadable_impls

        #idl_build_accounts_tokens
    };
    expanded.into()
}
