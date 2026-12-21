//! Builds the `let` bindings for the elements of a `seeds = [...]` array. Used
//! by the PDA check in `checks` and by the signer-seeds code in `init_cpi`,
//! which must derive byte-identical seed material for the same field.

use {proc_macro2::TokenStream, quote::quote};

/// True if `expr` names any identifier in `names` (cannot be const-evaluated).
pub(crate) fn mentions_any_name(expr: &syn::Expr, names: &[String]) -> bool {
    struct Finder<'a> {
        names: &'a [String],
        found: bool,
    }
    impl<'ast> syn::visit::Visit<'ast> for Finder<'_> {
        fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
            if node
                .path
                .get_ident()
                .is_some_and(|ident| self.names.iter().any(|name| ident == name))
            {
                self.found = true;
            }
            syn::visit::visit_expr_path(self, node);
        }
    }
    let mut finder = Finder {
        names,
        found: false,
    };
    syn::visit::Visit::visit_expr(&mut finder, expr);
    finder.found
}

enum SeedTrailingOp {
    /// Routed through `ToAddress::address` (identity impl on `Address`).
    Address,
    Other,
}

/// Peels one `.as_ref()`/`.as_bytes()` layer (preserving any leading `&`) and
/// detects a trailing `.address()` call.
fn peel_seed_wrapper(expr: &syn::Expr) -> (syn::Expr, SeedTrailingOp) {
    let peeled = match expr {
        syn::Expr::MethodCall(mc)
            if mc.args.is_empty() && (mc.method == "as_ref" || mc.method == "as_bytes") =>
        {
            (*mc.receiver).clone()
        }
        _ => expr.clone(),
    };

    let inspect = match &peeled {
        syn::Expr::Reference(r) => &*r.expr,
        other => other,
    };
    let op = match inspect {
        syn::Expr::MethodCall(mc) if mc.args.is_empty() && mc.method == "address" => {
            SeedTrailingOp::Address
        }
        _ => SeedTrailingOp::Other,
    };
    (peeled, op)
}

/// Binds one `seeds = [...]` element; shared by PDA check and `init` signer
/// seeds so both derive identical bytes.
pub(crate) fn seed_binding_tokens(expr: &syn::Expr, ident: &syn::Ident) -> TokenStream {
    let (peeled, op) = peel_seed_wrapper(expr);
    match op {
        SeedTrailingOp::Address => quote! {
            let #ident = naclac_lang::prelude::ToAddress::address(&(#peeled));
        },
        SeedTrailingOp::Other => quote! {
            let #ident = &#peeled;
        },
    }
}

/// Emits local arg bindings and a by-ref `Type::seeds(..)` call. Returned
/// bindings must stay in scope while the seed set is borrowed.
pub(crate) fn typed_seeds_call(
    call: &syn::ExprCall,
    prefix: &syn::Ident,
) -> (TokenStream, TokenStream) {
    let func = &call.func;
    let mut bindings = Vec::new();
    let mut refs = Vec::new();
    for (i, arg) in call.args.iter().enumerate() {
        let local = quote::format_ident!("{}_arg{}", prefix, i);
        let (peeled, op) = peel_seed_wrapper(arg);
        let value = match op {
            SeedTrailingOp::Address => {
                quote! { naclac_lang::prelude::ToAddress::address(&(#peeled)) }
            }
            SeedTrailingOp::Other => quote! { #arg },
        };
        bindings.push(quote! { let #local = #value; });
        refs.push(quote! { &#local });
    }
    (quote! { #(#bindings)* }, quote! { #func(#(#refs),*) })
}

/// Returns seed bindings and a `&[&[u8]]` expression (without bump); `tag`
/// keeps locals unique across multiple PDAs.
pub(crate) fn seed_slice_tokens(
    seeds: &crate::accounts::field::parser::PdaSeeds,
    field_ident: &syn::Ident,
    tag: &str,
) -> (TokenStream, TokenStream) {
    use crate::accounts::field::parser::PdaSeeds;
    match seeds {
        PdaSeeds::List(array) => {
            let bindings: Vec<TokenStream> = array
                .elems
                .iter()
                .enumerate()
                .map(|(i, expr)| {
                    let ident = quote::format_ident!("{}_{}_{}", tag, field_ident, i);
                    seed_binding_tokens(expr, &ident)
                })
                .collect();
            let refs: Vec<TokenStream> = (0..array.elems.len())
                .map(|i| {
                    let ident = quote::format_ident!("{}_{}_{}", tag, field_ident, i);
                    quote! { naclac_lang::prelude::AsRefByteSlice::as_ref_byte_slice(&#ident) }
                })
                .collect();
            (quote! { #(#bindings)* }, quote! { &[ #( #refs, )* ] })
        }
        PdaSeeds::Typed(call) => {
            let set = quote::format_ident!("{}_{}_set", tag, field_ident);
            let slices = quote::format_ident!("{}_{}_slices", tag, field_ident);
            let (arg_bindings, call) =
                typed_seeds_call(call, &quote::format_ident!("{}_{}", tag, field_ident));
            (
                quote! {
                    #arg_bindings
                    let #set = #call;
                    let #slices = #set.as_slices();
                },
                quote! { &#slices },
            )
        }
    }
}
