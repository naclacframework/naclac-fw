//! `#[seeds(PREFIX, seed, ..)]` on `#[account]` (with optional `bump = field`)
//! and on `#[derive(Seeds)]` (typed seeds, no stored bump). Generates
//! `seeds(..)`, `__naclac_const_pda`, and, when all seeds and `bump` are stored
//! fields, `with_signer_seeds`.

use {
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
    syn::{
        parse::{Parse, ParseStream},
        Expr, Ident, ItemStruct, Token, Type,
    },
};

/// Must match `naclac_core::prelude::MAX_PDA_SEEDS` (bump included).
const MAX_SEEDS: usize = 16;

/// `Account` restricts `SeedsFor` to the account itself; `Standalone` allows any.
#[derive(Clone, Copy)]
pub(super) enum Origin {
    Account,
    Standalone,
}

struct NamedSeed {
    name: Ident,
    ty: Option<Type>,
}

pub(super) struct SeedsSpec {
    prefix: Expr,
    parts: Vec<NamedSeed>,
    bump: Option<Ident>,
}

impl SeedsSpec {
    pub(super) fn bump_field(&self) -> Option<&Ident> {
        self.bump.as_ref()
    }
}

impl Parse for SeedsSpec {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let prefix: Expr = input.parse()?;
        let mut parts = Vec::new();
        let mut bump: Option<Ident> = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let name: Ident = input.parse()?;
            if name == "bump" && input.peek(Token![=]) {
                input.parse::<Token![=]>()?;
                let field: Ident = input.parse()?;
                if bump.replace(field).is_some() {
                    return Err(syn::Error::new_spanned(
                        name,
                        "Naclac Error: `#[seeds]` takes one `bump = <field>`.",
                    ));
                }
                continue;
            }
            let ty = if input.peek(Token![:]) {
                input.parse::<Token![:]>()?;
                Some(input.parse::<Type>()?)
            } else {
                None
            };
            parts.push(NamedSeed { name, ty });
        }
        Ok(SeedsSpec {
            prefix,
            parts,
            bump,
        })
    }
}

/// The `#[seeds(..)]` of `item`, if it has one. More than one is an error.
fn find_spec(item: &ItemStruct) -> syn::Result<Option<SeedsSpec>> {
    let mut found: Option<SeedsSpec> = None;
    for attr in item.attrs.iter().filter(|a| a.path().is_ident("seeds")) {
        let spec = attr.parse_args::<SeedsSpec>()?;
        if found.replace(spec).is_some() {
            return Err(syn::Error::new_spanned(
                attr,
                "Naclac Error: a type takes one `#[seeds(..)]`.",
            ));
        }
    }
    Ok(found)
}

pub(super) fn parse(item: &ItemStruct) -> syn::Result<Option<SeedsSpec>> {
    find_spec(item)
}

/// Expands `#[derive(Seeds)]` for a data-less PDA type.
pub(super) fn expand_derive(input: TokenStream) -> syn::Result<TokenStream> {
    let item: ItemStruct = syn::parse2(input).map_err(|error| {
        syn::Error::new(
            error.span(),
            "Naclac Error: `#[derive(Seeds)]` goes on a struct.",
        )
    })?;
    let Some(spec) = find_spec(&item)? else {
        return Err(syn::Error::new_spanned(
            &item.ident,
            "Naclac Error: `#[derive(Seeds)]` needs `#[seeds(PREFIX, name: Type, ..)]` on the struct.",
        ));
    };
    if let Some(bump) = &spec.bump {
        return Err(syn::Error::new_spanned(
            bump,
            "Naclac Error: a `Seeds` type holds no data, so it has no stored bump; sign with `seeds(..).signer_seeds(&bump)`.",
        ));
    }
    if let Some(untyped) = spec.parts.iter().find(|part| part.ty.is_none()) {
        return Err(syn::Error::new_spanned(
            &untyped.name,
            format!(
                "Naclac Error: seed `{name}` of a `Seeds` type needs a type, e.g. `{name}: Address`.",
                name = untyped.name
            ),
        ));
    }
    generate(&item, &spec, Origin::Standalone)
}

fn field_type<'a>(item: &'a ItemStruct, field: &Ident) -> syn::Result<&'a Type> {
    let found = match &item.fields {
        syn::Fields::Named(fields) => fields
            .named
            .iter()
            .find(|f| f.ident.as_ref() == Some(field))
            .map(|f| &f.ty),
        _ => None,
    };
    found.ok_or_else(|| {
        syn::Error::new_spanned(
            field,
            format!(
                "Naclac Error: `#[seeds]` names `{field}`, which is not a field of `{}`.",
                item.ident
            ),
        )
    })
}

fn part_type<'a>(item: &'a ItemStruct, part: &'a NamedSeed) -> syn::Result<&'a Type> {
    match &part.ty {
        Some(ty) => Ok(ty),
        None => field_type(item, &part.name),
    }
}

/// Emits the seed set, `seeds`, `__naclac_const_pda`, `SeedsFor`, and optional
/// `with_signer_seeds`. Reads fields via `SeedPart::borrow_seed_part(addr_of!(..))`
/// so packed fields are never referenced directly.
pub(super) fn generate(
    item: &ItemStruct,
    spec: &SeedsSpec,
    origin: Origin,
) -> syn::Result<TokenStream> {
    let name = &item.ident;
    let reads_fields = spec.bump.is_some() || spec.parts.iter().any(|part| part.ty.is_none());
    if reads_fields && !matches!(item.fields, syn::Fields::Named(_)) {
        return Err(syn::Error::new_spanned(
            &item.ident,
            "Naclac Error: `#[seeds]` needs an account with named fields.",
        ));
    }

    let total = spec.parts.len() + 2;
    if total > MAX_SEEDS {
        return Err(syn::Error::new_spanned(
            &spec.prefix,
            format!(
                "Naclac Error: `#[seeds]` makes {total} seeds with the prefix and bump; a PDA takes at most {MAX_SEEDS}."
            ),
        ));
    }

    let mut length_asserts = Vec::new();
    let mut bindings = Vec::new();
    let mut slices = Vec::new();
    for seed in &spec.parts {
        let part = &seed.name;
        let ty = part_type(item, seed)?;
        let binding = format_ident!("__seed_{}", part);
        let message = format!("Naclac Error: seed `{part}` is longer than one PDA seed may be.");
        length_asserts.push(quote! {
            const _: () = ::core::assert!(
                <#ty as naclac_lang::prelude::SeedPart>::LEN
                    <= naclac_lang::prelude::MAX_PDA_SEED_LEN,
                #message
            );
        });
        bindings.push(quote! {
            let #binding = unsafe {
                naclac_lang::prelude::SeedPart::borrow_seed_part(::core::ptr::addr_of!(self.#part))
            };
        });
        slices.push(quote! { ::core::convert::AsRef::<[u8]>::as_ref(&#binding) });
    }
    if let Some(bump) = &spec.bump {
        field_type(item, bump)?;
    }

    let prefix = &spec.prefix;
    let seed_count = total;
    let prefix_message = format!(
        "Naclac Error: the `#[seeds]` prefix of `{name}` is longer than one PDA seed may be."
    );

    let vis = &item.vis;
    let set_name = format_ident!("{}SeedSet", name);
    let part_names: Vec<&Ident> = spec.parts.iter().map(|part| &part.name).collect();
    let part_types: Vec<&Type> = spec
        .parts
        .iter()
        .map(|part| part_type(item, part))
        .collect::<syn::Result<_>>()?;
    let seeds_for = match origin {
        Origin::Account => quote! {
            impl naclac_lang::prelude::SeedsFor<#name> for #name {
                const VALID: bool = true;
            }
        },
        Origin::Standalone => quote! {
            impl<A> naclac_lang::prelude::SeedsFor<A> for #name {
                const VALID: bool = true;
            }
        },
    };
    let slice_count_with_bump = seed_count;
    let slice_count = seed_count - 1;
    let prefix_name_tokens = match &spec.prefix {
        Expr::Path(path) => match path.path.segments.last() {
            Some(segment) => {
                let text = segment.ident.to_string();
                quote! { Some(#text) }
            }
            None => quote! { None },
        },
        _ => quote! { None },
    };

    let every_seed_is_stored = spec.parts.iter().all(|part| part.ty.is_none());
    let with_signer_seeds = spec
        .bump
        .as_ref()
        .filter(|_| every_seed_is_stored)
        .map(|bump| {
            quote! {
                impl #name {
                    /// Calls `f` with this PDA's signer seeds (including stored bump).
                    #[inline(always)]
                    pub fn with_signer_seeds<R>(
                        &self,
                        f: impl ::core::ops::FnOnce(&[naclac_lang::prelude::CpiSigner]) -> R,
                    ) -> R {
                        #(#bindings)*
                        let __bump: [u8; 1] = [{ self.#bump }];
                        let __seeds = naclac_lang::prelude::SignerSeeds::new([
                            ::core::convert::AsRef::<[u8]>::as_ref(&#prefix),
                            #(#slices,)*
                            &__bump,
                        ]);
                        let __signer = [__seeds.signer()];
                        f(&__signer)
                    }
                }
            }
        });

    Ok(quote! {
        #(#length_asserts)*

        /// Borrowed seed set returned by `seeds(..)`.
        #vis struct #set_name<'a> {
            __prefix: &'static [u8],
            #( #part_names: <#part_types as naclac_lang::prelude::SeedPart>::Held<'a>, )*
            __borrow: ::core::marker::PhantomData<&'a ()>,
        }

        impl #set_name<'_> {
            /// The prefix and the seed fields, in order.
            #[inline(always)]
            pub fn as_slices(&self) -> [&[u8]; #slice_count] {
                [
                    self.__prefix,
                    #( ::core::convert::AsRef::<[u8]>::as_ref(&self.#part_names), )*
                ]
            }

            /// The same seeds with `bump` as the last one.
            #[inline(always)]
            pub fn as_slices_with_bump<'a>(&'a self, bump: &'a [u8; 1]) -> [&'a [u8]; #slice_count_with_bump] {
                [
                    self.__prefix,
                    #( ::core::convert::AsRef::<[u8]>::as_ref(&self.#part_names), )*
                    &bump[..],
                ]
            }

            /// Signer seeds with `bump` appended for `*_signed` CPI calls.
            #[inline(always)]
            pub fn signer_seeds<'a>(
                &'a self,
                bump: &'a [u8; 1],
            ) -> naclac_lang::prelude::SignerSeeds<'a, #slice_count_with_bump> {
                naclac_lang::prelude::SignerSeeds::new(self.as_slices_with_bump(bump))
            }
        }

        impl #name {
            /// Builds this PDA's borrowed seed set.
            #[inline(always)]
            pub fn seeds<'a>(#( #part_names: &'a #part_types ),*) -> #set_name<'a> {
                #set_name {
                    __prefix: ::core::convert::AsRef::<[u8]>::as_ref(&#prefix),
                    #( #part_names: naclac_lang::prelude::SeedPart::hold(#part_names), )*
                    __borrow: ::core::marker::PhantomData,
                }
            }

            #[doc(hidden)]
            pub const fn __naclac_const_pda(
                #( #part_names: #part_types, )*
                __program: &naclac_lang::prelude::Address,
            ) -> (naclac_lang::prelude::Address, u8) {
                naclac_lang::prelude::find_program_address_const(
                    &[
                        &naclac_lang::prelude::ConstSeed(#prefix).bytes(),
                        #( &naclac_lang::prelude::ConstSeed(#part_names).bytes(), )*
                    ],
                    __program,
                )
            }

            #[cfg(feature = "idl-build")]
            #[doc(hidden)]
            pub fn __naclac_idl_prefix_seed() -> naclac_lang::naclac_idl::idl_build_accounts::IdlSeedBuild {
                let prefix: &[u8] = ::core::convert::AsRef::<[u8]>::as_ref(&#prefix);
                let name: Option<&str> = #prefix_name_tokens;
                naclac_lang::naclac_idl::idl_build_accounts::IdlSeedBuild::Const {
                    value: prefix.to_vec(),
                    name: name.map(Into::into),
                    constant: name.map(|n| {
                        naclac_lang::naclac_idl::idl_type::constant_of(n, vec![], &#prefix)
                    }),
                }
            }
        }

        const _: () = ::core::assert!(
            (#prefix).len() <= naclac_lang::prelude::MAX_PDA_SEED_LEN,
            #prefix_message
        );

        #seeds_for

        #with_signer_seeds
    })
}

#[cfg(test)]
#[path = "../../tests/unit/account/seeds.rs"]
mod tests;
