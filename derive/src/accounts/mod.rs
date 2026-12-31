//! `#[derive(Accounts)]`: parses an Accounts struct and assembles per-layout
//! variants plus shared `Bumps`, `LoadableAccounts`, pinocchio loader,
//! `teardown`, `account_metas`, and optional `idl-build` output.

mod account_metas;
mod bumps;
mod cpi_handles;
pub(crate) mod field;
mod field_loaders;
mod group;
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
        accounts::field::{
            checks, load_order,
            parser::{self, FieldGroup},
            realloc,
        },
        type_classify,
    },
    bumps::Bumps,
    ix_args::InstructionArgs,
    layout::Layout,
    proc_macro::TokenStream,
    proc_macro2::TokenStream as TokenStream2,
    quote::quote,
    remaining::RemainingField,
    syn::{parse_macro_input, Data, DeriveInput, Fields, FieldsNamed},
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
    /// The members of the struct literal, with each group's accounts in a literal of their own.
    fn struct_instantiation(&self) -> Vec<TokenStream2> {
        let mut members = Vec::new();
        let mut fields = self.fields.iter().peekable();
        while let Some(field) = fields.next() {
            let first = &field.ident;
            let Some(FieldGroup { ident, path }) = &field.group else {
                members.push(quote! { #first });
                continue;
            };
            let mut accounts = vec![first];
            while let Some(next) = fields.next_if(|next| {
                next.group
                    .as_ref()
                    .is_some_and(|group| group.ident == *ident)
            }) {
                accounts.push(&next.ident);
            }
            members.push(quote! { #ident: #path { #(#accounts),* } });
        }
        if let Some(remaining) = self.remaining {
            let ident = &remaining.ident;
            members.push(quote! { #ident });
        }
        members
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

/// Expands `#[derive(Accounts)]`. A struct with groups is expanded by `expand_with_groups`, once
/// the macros of its groups have passed their structs along.
pub fn expand_derive_accounts(item: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(item as DeriveInput);
    let fields = match named_fields(&ast) {
        Ok(fields) => fields,
        Err(err) => return err.to_compile_error().into(),
    };
    let helper = group::helper_macro(&ast);
    let expanded = match group::next_call(&quote! { #ast }, fields, &[]) {
        Ok(Some(call)) => Ok(call),
        Ok(None) => expand_struct(&ast, fields, &[]),
        Err(err) => Err(err),
    }
    .unwrap_or_else(|err| err.to_compile_error());
    quote! {
        #helper
        #expanded
    }
    .into()
}

/// Expands `__accounts_with_groups!`: asks the next group for its struct, or expands the struct
/// when every group is known.
pub fn expand_with_groups(input: TokenStream) -> TokenStream {
    let collected = parse_macro_input!(input as group::Collected);
    with_groups(collected)
        .unwrap_or_else(|err| err.to_compile_error())
        .into()
}

fn with_groups(collected: group::Collected) -> syn::Result<TokenStream2> {
    let group::Collected { outer, groups } = collected;
    let ast: DeriveInput = syn::parse2(outer.clone())?;
    if let Some(call) = group::next_call(&outer, named_fields(&ast)?, &groups)? {
        return Ok(call);
    }
    let ast: DeriveInput = syn::parse2(group::resolve_at_call_site(outer))?;
    let groups = groups
        .into_iter()
        .map(|tokens| syn::parse2(group::resolve_at_call_site(tokens)))
        .collect::<syn::Result<Vec<DeriveInput>>>()?;
    let flat = group::flatten(&ast, named_fields(&ast)?, &groups)?;
    expand_struct(&ast, &flat.fields, &flat.groups)
}

fn named_fields(ast: &DeriveInput) -> syn::Result<&FieldsNamed> {
    let struct_name = &ast.ident;
    let fields = match &ast.data {
        Data::Struct(data_struct) => match &data_struct.fields {
            Fields::Named(fields) => fields,
            _ => {
                return Err(syn::Error::new_spanned(
                    struct_name,
                    "Naclac Error: #[derive(Accounts)] must have named fields.",
                ));
            }
        },
        _ => {
            return Err(syn::Error::new_spanned(
                struct_name,
                "Naclac Error: #[derive(Accounts)] can only be used on structs.",
            ));
        }
    };
    if let Some(param) = ast.generics.params.first() {
        return Err(syn::Error::new_spanned(
            param,
            "Naclac Error: an Accounts struct takes no generic or lifetime parameters; its \
             account types need none. Remove them.",
        ));
    }
    Ok(fields)
}

/// The expansion of an Accounts struct whose declared accounts are `fields`, emitting each layout
/// behind `#[cfg(feature = "...")]` for the calling crate's compiler to select. `groups` holds the
/// group of each field, and is empty for a struct without groups.
fn expand_struct(
    ast: &DeriveInput,
    fields_named: &FieldsNamed,
    groups: &[Option<FieldGroup>],
) -> syn::Result<TokenStream2> {
    let struct_name = &ast.ident;

    for field in &fields_named.named {
        let ty = &field.ty;
        if type_classify::is_deprecated_pubkey(ty) {
            return Err(syn::Error::new_spanned(ty, PUBKEY_DEPRECATED));
        }
    }

    let (declared_fields_named, remaining_field) = remaining::split(fields_named)?;
    let fields_named = &declared_fields_named;

    let mut parsed_fields = parser::parse_struct_fields(fields_named)?;
    for (field, group) in parsed_fields.iter_mut().zip(groups) {
        field.group = group.clone();
    }
    let args = InstructionArgs::parse(&ast.attrs);

    for ty in &args.types {
        if type_classify::is_deprecated_pubkey(ty) {
            return Err(syn::Error::new_spanned(ty, PUBKEY_DEPRECATED));
        }
    }

    let load_order = load_order::load_order(&parsed_fields)?;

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
    let cpi_handles = cpi_handles::build(&ast.vis, struct_name, &parsed_fields);
    let cpi_handles_struct_def = &cpi_handles.struct_def;
    let cpi_handles_method = &cpi_handles.method;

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

    Ok(quote! {
        #bumps_struct_def
        #cpi_handles_struct_def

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
            #cpi_handles_method
        }

        #declared_count_guard
        #remaining_guards
        #zc_size_guard_consts
        #borsh_size_guard_consts
        #wincode_size_guard_consts

        #loadable_impls

        #idl_build_accounts_tokens
    })
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/both_styles.rs"]
mod both_styles;
