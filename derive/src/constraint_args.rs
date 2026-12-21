//! `#[constraint_args]`: the setters a constraint plugin's `Args` struct needs
//! so `#[derive(Accounts)]` can build it from the keys written in an
//! `#[account(namespace::key = value)]` attribute.

use {
    crate::common::diagnostics::reject_nonempty_attr,
    proc_macro2::TokenStream,
    quote::quote,
    syn::{GenericArgument, ItemStruct, PathArguments, Type},
};

/// Generates `#[inline(always)]` setters for each `Option<T>` field. Every
/// field must be a named `Option<..>` so omitted keys stay `None`.
pub fn expand(
    attr: proc_macro::TokenStream,
    item: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    if let Some(err) = reject_nonempty_attr(&attr, "constraint_args") {
        return err;
    }
    let input = syn::parse_macro_input!(item as ItemStruct);
    match setters(&input) {
        Ok(setters) => quote! { #input #setters }.into(),
        Err(err) => {
            let err = err.to_compile_error();
            quote! { #input #err }.into()
        }
    }
}

fn setters(input: &ItemStruct) -> syn::Result<TokenStream> {
    let syn::Fields::Named(fields) = &input.fields else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "Naclac Error: #[constraint_args] needs a struct with named fields, one per key.",
        ));
    };
    let mut methods = Vec::new();
    for field in &fields.named {
        let Some(key) = &field.ident else {
            continue;
        };
        let Some(value_ty) = option_inner(&field.ty) else {
            return Err(syn::Error::new_spanned(
                &field.ty,
                format!(
                    "Naclac Error: constraint key `{key}` must have type `Option<..>`, so it can \
                     be left out of the attribute."
                ),
            ));
        };
        methods.push(quote! {
            #[inline(always)]
            pub fn #key(mut self, value: #value_ty) -> Self {
                self.#key = ::core::option::Option::Some(value);
                self
            }
        });
    }
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics #name #ty_generics #where_clause {
            #(#methods)*
        }
    })
}

fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else {
        return None;
    };
    let last = path.path.segments.last()?;
    if last.ident != "Option" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first()? {
        GenericArgument::Type(inner) if args.args.len() == 1 => Some(inner),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/constraint_args.rs"]
mod tests;
