//! Deserializes a handler's instruction arguments from `instruction_data`,
//! emitting every layout behind its own `#[cfg(feature = ...)]`.

use {
    crate::{
        common::{arg_read::zero_copy_read, cfg_gates},
        type_classify::{self, DynamicKind},
    },
    proc_macro2::TokenStream,
    quote::quote,
    std::collections::HashSet,
    syn::{Ident, Type},
};

pub(super) struct ArgsCode<'a> {
    pub(super) deserialization: TokenStream,
    /// Arguments typed `&[u8]` borrow the tail of `instruction_data`.
    pub(super) slice_arg_names: Vec<&'a Ident>,
    pub(super) slice_start: TokenStream,
}

struct ArgKind {
    zero_copy_vec: bool,
    zero_copy_string: bool,
}

impl ArgKind {
    fn of(ty: &Type) -> Self {
        let kind = type_classify::classify_dynamic(ty);
        ArgKind {
            zero_copy_vec: matches!(kind, DynamicKind::ZcVec),
            zero_copy_string: matches!(kind, DynamicKind::ZcString),
        }
    }

    fn is_zero_copy_collection(&self) -> bool {
        self.zero_copy_vec || self.zero_copy_string
    }
}

pub(super) fn deserialize<'a>(
    arg_names: &[&'a Ident],
    arg_types: &[&Type],
    heap_allowed_args: &HashSet<Ident>,
    ix_disc_len: usize,
) -> ArgsCode<'a> {
    let zero_copy_cfg = cfg_gates::zero_copy();
    let borsh_cfg = cfg_gates::borsh();
    let wincode_cfg = cfg_gates::wincode();

    let mut deserialization_logic = Vec::new();
    let mut slice_arg_names = Vec::new();
    let mut has_non_slice_args = false;
    let mut misplaced_slices = Vec::new();

    for (index, (name, ty)) in arg_names.iter().zip(arg_types.iter()).enumerate() {
        if type_classify::is_byte_slice_ref(ty) {
            if index + 1 != arg_names.len() {
                let message = format!(
                    "Naclac Error: `&[u8]` argument '{name}' takes the rest of the instruction \
                     data, so it must be the last argument."
                );
                misplaced_slices.push(syn::Error::new_spanned(name, message).to_compile_error());
            }
            slice_arg_names.push(*name);
            continue;
        }
        has_non_slice_args = true;

        let kind = ArgKind::of(ty);
        let zero_copy_stmt = zero_copy_read(
            name,
            ty,
            &quote! { instruction_data },
            &quote! { __ix_offset },
            heap_allowed_args.contains(*name),
        );
        let borsh_stmt = borsh_stmt(name, ty, &kind);
        let wincode_stmt = wincode_stmt(name, ty, &kind);

        deserialization_logic.push(quote! {
            #zero_copy_cfg
            #zero_copy_stmt
            #borsh_cfg
            #borsh_stmt
            #wincode_cfg
            #wincode_stmt
        });
    }

    let deserialization = if has_non_slice_args {
        quote! {
            #( #misplaced_slices )*
            let mut __ix_offset: usize = #ix_disc_len;
            #( #deserialization_logic )*
        }
    } else {
        quote! {
            #( #misplaced_slices )*
            #( #deserialization_logic )*
        }
    };
    let slice_start = if has_non_slice_args {
        quote! { __ix_offset }
    } else {
        quote! { #ix_disc_len }
    };
    ArgsCode {
        deserialization,
        slice_arg_names,
        slice_start,
    }
}

/// Emits Borsh deserialization; `ZcVec`/`ZcString` become a `compile_error!`
/// that still binds `name` to avoid secondary unbound-name errors.
fn borsh_stmt(name: &Ident, ty: &Type, kind: &ArgKind) -> TokenStream {
    let is_zero_copy_vec = kind.zero_copy_vec;
    let is_zero_copy_collection = kind.is_zero_copy_collection();
    if is_zero_copy_collection {
        let found_ty = if is_zero_copy_vec {
            "ZcVec<T>"
        } else {
            "ZcString"
        };
        let msg = format!(
            "Naclac Error: argument '{}' has type '{}', which Borsh can't encode (it is a view \
             into the instruction data). Use Vec<T> or String.",
            name, found_ty
        );
        quote! {
            let #name: #ty = { compile_error!(#msg); (|| -> #ty { unreachable!() })() };
        }
    } else {
        quote! {
            let #name = {
                let mut __r: &[u8] = &instruction_data[__ix_offset..];
                let __val = <#ty as naclac_lang::prelude::BorshDeserialize>::deserialize(&mut __r)
                    .map_err(|_| naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0))?;
                __ix_offset = instruction_data.len() - __r.len();
                __val
            };
        }
    }
}

/// Emits Wincode deserialization; rejects `ZcVec`/`ZcString` like `borsh_stmt`.
fn wincode_stmt(name: &Ident, ty: &Type, kind: &ArgKind) -> TokenStream {
    let is_zero_copy_vec = kind.zero_copy_vec;
    let is_zero_copy_collection = kind.is_zero_copy_collection();
    if is_zero_copy_collection {
        let found_ty = if is_zero_copy_vec {
            "ZcVec<T>"
        } else {
            "ZcString"
        };
        let msg = format!(
            "Naclac Error: argument '{}' has type '{}', which Wincode can't encode (it is a \
             view into the instruction data). Use Vec<T> or String.",
            name, found_ty
        );
        quote! {
            let #name: #ty = { compile_error!(#msg); (|| -> #ty { unreachable!() })() };
        }
    } else {
        quote! {
            let #name = {
                let mut __r: &[u8] = &instruction_data[__ix_offset..];
                let __val: #ty = naclac_lang::prelude::wincode::config::deserialize_from(&mut __r, naclac_lang::prelude::wincode_config::CONFIG)
                    .map_err(|_| naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0))?;
                __ix_offset = instruction_data.len() - __r.len();
                __val
            };
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/program/handler/args.rs"]
mod tests;
