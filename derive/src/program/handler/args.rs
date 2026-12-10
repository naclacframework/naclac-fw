//! Deserializing a handler's instruction arguments out of `instruction_data`.
//! Every layout is generated, each behind its own `#[cfg(feature = ...)]`
//! resolved by the calling crate's compiler.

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

/// The generated argument-reading code of one handler.
pub(super) struct ArgsCode<'a> {
    /// Binds every non-slice argument from `instruction_data`, starting at the
    /// discriminator length.
    pub(super) deserialization: TokenStream,
    /// Arguments typed `&[u8]`, which borrow the rest of `instruction_data`
    /// instead of being deserialized.
    pub(super) slice_arg_names: Vec<&'a Ident>,
    /// The offset in `instruction_data` where a `&[u8]` argument starts: right
    /// after the other arguments, or after the discriminator when there are none.
    pub(super) slice_start: TokenStream,
}

/// Whether an argument's declared type is a zero-copy view, which only the
/// zero-copy layout can read.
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

/// The argument-reading code for the handler arguments `arg_names`/`arg_types`.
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
    // `__ix_offset` is declared only when some argument needs it, so an
    // instruction with no arguments gets no dead code.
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

/// The Borsh statement reading one argument. Borsh decodes `Vec<T>`/`String`
/// natively, so one `BorshDeserialize` call covers every other shape.
/// `ZcVec<T>`/`ZcString` are views with no bytes of their own, so a purpose-built
/// error replaces the call. That error still binds `name` (to a `!`-typed
/// `unreachable!()`), as the handler call references it later and an unbound
/// name would add a second, unrelated error.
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

/// The Wincode statement reading one argument; see `borsh_stmt` for why a
/// `ZcVec`/`ZcString` becomes an error.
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
