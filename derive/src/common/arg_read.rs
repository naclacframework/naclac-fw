//! The zero-copy read of one instruction argument from the instruction data,
//! shared by a handler's arguments, an Accounts struct's `#[instruction(..)]`
//! and an `#[instruction_args]` struct's fields, so all three decode the same
//! bytes the same way.

use {
    crate::{
        common::diagnostics::heap_collection_warning,
        type_classify::{self, DynamicKind},
    },
    proc_macro2::TokenStream,
    quote::quote,
    syn::{Ident, Type},
};

/// One `let #name = { .. };` statement reading a value of type `ty` from the
/// `&[u8]` expression `data` at the `usize` place `offset` (`__ix_offset` or
/// `*offset`), and advancing `offset` past it, so a `#[cfg]` before it gates
/// the whole read. A fixed-size type is read through `NaclacArgs`; a
/// `ZcVec`/`ZcString`/`Vec`/`String` is a little-endian `u32` byte length and
/// the bytes, except `Vec<Vec<u8>>`/`Vec<String>`, whose `u32` is an element
/// count with each element length-prefixed. Short data, a length past the end
/// and a value that fails validation are `InvalidInstructionData`. A heap
/// `Vec`/`String` warns unless `heap_allowed`.
pub(crate) fn zero_copy_read(
    name: &Ident,
    ty: &Type,
    data: &TokenStream,
    offset: &TokenStream,
    heap_allowed: bool,
) -> TokenStream {
    let invalid = quote! { naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0) };
    let kind = type_classify::classify_dynamic(ty);
    let inner = type_classify::first_generic_type(ty);

    let warning = match kind {
        DynamicKind::HeapVec if !heap_allowed => {
            heap_collection_warning(&name.to_string(), "Vec<T>", "ZcVec<T>")
        }
        DynamicKind::HeapString if !heap_allowed => {
            heap_collection_warning(&name.to_string(), "String", "ZcString")
        }
        _ => quote! {},
    };

    let read_prefix = quote! {
        if #data.len() < #offset + 4 {
            return Err(#invalid);
        }
        let mut __len_bytes = [0u8; 4];
        __len_bytes.copy_from_slice(&#data[#offset..#offset + 4]);
        let __len = u32::from_le_bytes(__len_bytes) as usize;
        #offset += 4;
    };
    let take_bytes = quote! {
        let __end = match (#offset).checked_add(__len) {
            Some(end) if end <= #data.len() => end,
            _ => return Err(#invalid),
        };
        let __bytes = &#data[#offset..__end];
        #offset = __end;
    };

    let value = match kind {
        DynamicKind::Fixed | DynamicKind::OptionPod => quote! {
            <#ty as naclac_lang::prelude::NaclacArgs>::naclac_deserialize(#data, &mut #offset)?
        },
        DynamicKind::ZcVec if inner.is_none() => quote! {{
            compile_error!("Naclac Error: `ZcVec` needs an element type, e.g. `ZcVec<u8>`.");
            unreachable!()
        }},
        DynamicKind::ZcVec | DynamicKind::ZcString => {
            let view_ty = type_classify::zc_view_type(ty);
            quote! {{
                #read_prefix
                #take_bytes
                <#view_ty>::from_bytes_bounded(__bytes)?
            }}
        }
        DynamicKind::HeapString => quote! {{
            #read_prefix
            #take_bytes
            naclac_lang::prelude::String::from_utf8(__bytes.to_vec()).map_err(|_| #invalid)?
        }},
        DynamicKind::HeapVec => match inner {
            None => quote! {{
                compile_error!("Naclac Error: `Vec` needs an element type, e.g. `Vec<u8>`.");
                unreachable!()
            }},
            Some(inner)
                if type_classify::is_exactly(inner, "Vec")
                    || type_classify::is_exactly(inner, "String") =>
            {
                quote! {{
                    #read_prefix
                    naclac_lang::prelude::read_length_prefixed_items(#data, &mut #offset, __len)?
                }}
            }
            Some(inner) if type_classify::is_exactly(inner, "u8") => quote! {{
                #read_prefix
                #take_bytes
                __bytes.to_vec()
            }},
            Some(inner) => quote! {{
                #read_prefix
                #take_bytes
                let __size = <#inner as naclac_lang::prelude::NaclacPod>::naclac_size();
                if __size == 0 || __bytes.len() % __size != 0 {
                    return Err(#invalid);
                }
                let mut __items = naclac_lang::prelude::Vec::with_capacity(__bytes.len() / __size);
                for __chunk in __bytes.chunks_exact(__size) {
                    __items.push(
                        <#inner as naclac_lang::prelude::NaclacPod>::naclac_try_from_bytes(__chunk)
                            .ok_or_else(|| #invalid)?,
                    );
                }
                __items
            }},
        },
    };

    quote! {
        let #name = {
            #warning
            #value
        };
    }
}

#[cfg(test)]
#[path = "../../tests/unit/common/arg_read.rs"]
mod tests;
