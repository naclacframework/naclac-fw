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
    /// Arguments marked `#[allow_heap]`, which skip the heap-collection
    /// warning. The marker needs no stripping here: it sits inside
    /// `#[instruction(...)]`, whose contents rustc never validates.
    heap_allowed: HashSet<syn::Ident>,
    /// A malformed `#[instruction(...)]`. It is embedded as a `compile_error!`
    /// in the deserializer and not returned early, so the struct's `Bumps`,
    /// `LoadableAccounts` and teardown impls still generate and the single
    /// real error is not buried under errors from the macros that need them.
    parse_error: Option<syn::Error>,
}

/// Every `#[instruction(..)]` argument binds a plain name: one that does not
/// leaves the arguments after it reading the wrong bytes.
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

    /// The statements binding every instruction argument from
    /// `instruction_data`, for `layout`.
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

    /// The binding of the unread instruction data `__r` the Borsh and Wincode
    /// reads advance. It is mutable only when some argument is read through it.
    fn reader_binding(&self) -> TokenStream {
        if self
            .types
            .iter()
            .all(|ty| type_classify::is_byte_slice_ref(ty))
        {
            quote! { let __r: &[u8] = &instruction_data[__NACLAC_IX_DISC_LEN..]; }
        } else {
            quote! { let mut __r: &[u8] = &instruction_data[__NACLAC_IX_DISC_LEN..]; }
        }
    }

    /// The statement reading one argument in the zero-copy layout, the same
    /// read the handler's own arguments use (`common::arg_read`). A `&[u8]`
    /// argument borrows the rest of the instruction data.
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
