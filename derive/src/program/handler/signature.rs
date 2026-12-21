//! A handler's signature: normalising its `Context<..>` and
//! `ZcVec`/`ZcString` parameters, and reading out its accounts struct and
//! instruction arguments.

use {
    crate::type_classify,
    std::collections::HashSet,
    syn::{FnArg, Ident, ItemFn, Pat, Type},
};

/// Strips `#[allow_heap]`, qualifies `ZcVec`/`ZcString` prelude paths (keeping
/// caps), and normalizes `Context<T>`. Returns arguments marked `#[allow_heap]`.
pub(super) fn rewrite_signature(new_func: &mut ItemFn) -> syn::Result<HashSet<Ident>> {
    let mut heap_allowed_args: HashSet<Ident> = HashSet::new();
    for arg in &mut new_func.sig.inputs {
        if let FnArg::Typed(pat_type) = arg {
            let had_allow_heap = pat_type
                .attrs
                .iter()
                .any(|a| a.path().is_ident("allow_heap"));
            pat_type.attrs.retain(|a| !a.path().is_ident("allow_heap"));
            if had_allow_heap {
                if let Pat::Ident(pat_ident) = &*pat_type.pat {
                    heap_allowed_args.insert(pat_ident.ident.clone());
                }
            }

            let ty = &pat_type.ty;
            if type_classify::is_exactly(ty, "ZcVec")
                && type_classify::first_generic_type(ty).is_none()
            {
                return Err(syn::Error::new_spanned(
                    ty,
                    "Naclac Error: `ZcVec` needs an element type, e.g. `ZcVec<u8>`.",
                ));
            }
            if type_classify::is_exactly(ty, "ZcVec") || type_classify::is_exactly(ty, "ZcString") {
                if let Some(view_ty) = type_classify::zc_view_type(ty) {
                    *pat_type.ty = syn::parse2(view_ty)?;
                }
            }

            let mut inner_ty = (*pat_type.ty).clone();

            if let Type::Reference(r) = &inner_ty {
                inner_ty = (*r.elem).clone();
            }

            if let Type::Path(type_path) = &mut inner_ty {
                if let Some(segment) = type_path.path.segments.last_mut() {
                    if segment.ident == "Context" {
                        if let syn::PathArguments::AngleBracketed(args) = &mut segment.arguments {
                            let mut type_arg_idx = None;
                            for (i, arg) in args.args.iter().enumerate() {
                                if let syn::GenericArgument::Type(_) = arg {
                                    type_arg_idx = Some(i);
                                    break;
                                }
                            }

                            if let Some(idx) = type_arg_idx {
                                if let syn::GenericArgument::Type(Type::Path(inner_path)) =
                                    &mut args.args[idx]
                                {
                                    if let Some(last_seg) = inner_path.path.segments.last_mut() {
                                        last_seg.arguments = syn::PathArguments::None;
                                    }
                                }

                                let mut new_args = syn::punctuated::Punctuated::<
                                    syn::GenericArgument,
                                    syn::Token![,],
                                >::new();
                                new_args.push(args.args[idx].clone());
                                args.args = new_args;
                            }
                        }

                        // Strip references so CPI wrappers see plain `Context<T>`.
                        *pat_type.ty = syn::parse_quote! { #inner_ty };
                    }
                }
            }
        }
    }
    Ok(heap_allowed_args)
}

pub(super) struct HandlerSignature<'a> {
    pub(super) ctx_struct: syn::Path,
    pub(super) arg_names: Vec<&'a Ident>,
    pub(super) arg_types: Vec<&'a Type>,
}

pub(super) fn parse_signature(func: &ItemFn) -> syn::Result<HandlerSignature<'_>> {
    let mut context_struct_name = None;
    let mut arg_names = Vec::new();
    let mut arg_types = Vec::new();

    for (position, arg) in func.sig.inputs.iter().enumerate() {
        let FnArg::Typed(pat_type) = arg else {
            return Err(syn::Error::new_spanned(
                arg,
                "Naclac Error: an instruction handler can't take `self`.",
            ));
        };
        let Pat::Ident(pat_ident) = &*pat_type.pat else {
            return Err(syn::Error::new_spanned(
                &pat_type.pat,
                "Naclac Error: instruction arguments must be plain names, like `amount: u64`.",
            ));
        };
        if let Some(ctx_path) = extract_context_struct(&pat_type.ty) {
            if context_struct_name.is_some() {
                return Err(syn::Error::new_spanned(
                    &pat_type.ty,
                    "Naclac Error: an instruction handler takes exactly one `Context` argument.",
                ));
            }
            if position != 0 {
                return Err(syn::Error::new_spanned(
                    &pat_type.ty,
                    "Naclac Error: the `Context` argument must come first.",
                ));
            }
            context_struct_name = Some(ctx_path);
        } else {
            arg_names.push(&pat_ident.ident);
            arg_types.push(&*pat_type.ty);
        }
    }

    let Some(ctx_struct) = context_struct_name else {
        return Err(syn::Error::new_spanned(
            &func.sig.ident,
            format!(
                "Naclac Error: instruction '{}' must have a Context argument.",
                func.sig.ident
            ),
        ));
    };
    Ok(HandlerSignature {
        ctx_struct,
        arg_names,
        arg_types,
    })
}

/// Extracts the accounts struct path from `Context<T>` or `&mut Context<T>`.
fn extract_context_struct(ty: &Type) -> Option<syn::Path> {
    let ty_path = match ty {
        Type::Path(p) => Some(p),
        Type::Reference(r) => {
            if let Type::Path(p) = &*r.elem {
                Some(p)
            } else {
                None
            }
        }
        _ => None,
    };

    if let Some(type_path) = ty_path {
        if let Some(segment) = type_path.path.segments.last() {
            if segment.ident == "Context" {
                if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                    for arg in &args.args {
                        if let syn::GenericArgument::Type(Type::Path(inner_path)) = arg {
                            let mut path = inner_path.path.clone();
                            if let Some(last_segment) = path.segments.last_mut() {
                                last_segment.arguments = syn::PathArguments::None;
                            }
                            return Some(path);
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "../../../tests/unit/program/handler/signature.rs"]
mod tests;
