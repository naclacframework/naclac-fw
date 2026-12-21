//! The `#[instruction(...)]` arguments of an Accounts struct: parsing them off
//! the struct and generating, per layout, the code that reads them out of the
//! instruction data inside `load_and_validate`.

use {
    super::layout::Layout,
    crate::{common::arg_read::zero_copy_read, type_classify},
    proc_macro2::TokenStream,
    quote::quote,
    std::collections::HashSet,
};

pub(super) struct InstructionArgs {
    pub(super) names: Vec<syn::Ident>,
    pub(super) types: Vec<syn::Type>,
    heap_allowed: HashSet<syn::Ident>,
    /// Embedded as `compile_error!` in the deserializer so sibling impls still emit.
    parse_error: Option<syn::Error>,
}

fn plain_name_error(tokens: &impl quote::ToTokens) -> syn::Error {
    syn::Error::new_spanned(
        tokens,
        "Naclac Error: `#[instruction(..)]` arguments must be plain names, like `amount: u64`.",
    )
}

impl InstructionArgs {
    pub(super) fn parse(attrs: &[syn::Attribute]) -> Self {
        let mut args = InstructionArgs {
            names: Vec::new(),
            types: Vec::new(),
            heap_allowed: HashSet::new(),
            parse_error: None,
        };
        for attr in attrs {
            if !attr.path().is_ident("instruction") {
                continue;
            }
            match attr.parse_args_with(
                syn::punctuated::Punctuated::<syn::FnArg, syn::Token![,]>::parse_terminated,
            ) {
                Ok(parsed_args) => {
                    for arg in parsed_args {
                        let syn::FnArg::Typed(pat_type) = &arg else {
                            args.parse_error = Some(plain_name_error(&arg));
                            continue;
                        };
                        let syn::Pat::Ident(pat_ident) = &*pat_type.pat else {
                            args.parse_error = Some(plain_name_error(&pat_type.pat));
                            continue;
                        };
                        if pat_type
                            .attrs
                            .iter()
                            .any(|a| a.path().is_ident("allow_heap"))
                        {
                            args.heap_allowed.insert(pat_ident.ident.clone());
                        }
                        args.names.push(pat_ident.ident.clone());
                        args.types.push((*pat_type.ty).clone());
                    }
                }
                Err(err) => args.parse_error = Some(err),
            }
        }
        for (index, (name, ty)) in args.names.iter().zip(&args.types).enumerate() {
            if type_classify::is_byte_slice_ref(ty)
                && index + 1 != args.names.len()
                && args.parse_error.is_none()
            {
                let message = format!(
                    "Naclac Error: `&[u8]` argument '{name}' takes the rest of the instruction \
                     data, so it must be the last argument."
                );
                args.parse_error = Some(syn::Error::new_spanned(name, message));
            }
        }
        args
    }

    pub(super) fn deserializer(&self, layout: Layout) -> TokenStream {
        if let Some(err) = &self.parse_error {
            return err.to_compile_error();
        }
        if self.names.is_empty() {
            return quote! {};
        }
        let names = &self.names;
        let types = &self.types;
        match layout {
            Layout::ZeroCopy => {
                let reads = names
                    .iter()
                    .zip(types.iter())
                    .map(|(name, ty)| self.zero_copy_read(name, ty));
                quote! {
                    let mut __ix_offset: usize = __NACLAC_IX_DISC_LEN;
                    #(#reads)*
                    #(let _ = &#names;)*
                }
            }
            Layout::Borsh => {
                let reads = names.iter().zip(types.iter()).map(|(name, ty)| {
                    if type_classify::is_byte_slice_ref(ty) {
                        return quote! { let #name: &[u8] = __r; };
                    }
                    quote! {
                        let #name = <#ty as naclac_lang::prelude::BorshDeserialize>::deserialize(&mut __r)
                            .map_err(|_| naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0))?;
                    }
                });
                let reader = self.reader_binding();
                quote! {
                    #reader
                    #(#reads)*
                    #(let _ = &#names;)*
                }
            }
            Layout::Wincode => {
                let reads = names.iter().zip(types.iter()).map(|(name, ty)| {
                    if type_classify::is_byte_slice_ref(ty) {
                        return quote! { let #name: &[u8] = __r; };
                    }
                    quote! {
                        let #name : #ty = naclac_lang::prelude::wincode::config::deserialize_from(&mut __r, naclac_lang::prelude::wincode_config::CONFIG)
                            .map_err(|_| naclac_lang::prelude::NaclacError::InvalidInstructionData.err(0))?;
                    }
                });
                let reader = self.reader_binding();
                quote! {
                    #reader
                    #(#reads)*
                    #(let _ = &#names;)*
                }
            }
        }
    }

    fn reader_binding(&self) -> TokenStream {
        if self.types.iter().all(type_classify::is_byte_slice_ref) {
            quote! { let __r: &[u8] = &instruction_data[__NACLAC_IX_DISC_LEN..]; }
        } else {
            quote! { let mut __r: &[u8] = &instruction_data[__NACLAC_IX_DISC_LEN..]; }
        }
    }

    fn zero_copy_read(&self, name: &syn::Ident, ty: &syn::Type) -> TokenStream {
        if type_classify::is_byte_slice_ref(ty) {
            return quote! { let #name = &instruction_data[__ix_offset..]; };
        }
        zero_copy_read(
            name,
            ty,
            &quote! { instruction_data },
            &quote! { __ix_offset },
            self.heap_allowed.contains(name),
        )
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/ix_args.rs"]
mod tests;
