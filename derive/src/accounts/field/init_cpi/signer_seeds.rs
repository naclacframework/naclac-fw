//! The PDA signer seeds a created account (or a PDA payer) signs the creation
//! CPI with, bound as locals in the generated `load_and_validate`.

use {
    crate::accounts::field::{
        checks::{seed_binding_tokens, typed_seeds_call},
        parser::{ParsedField, PdaSeeds},
    },
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
};

/// The local a created account's own `SignerSeeds` are bound to, when it is a PDA.
pub(crate) const OWN_SIGNER: &str = "__signer_seed_set";

struct BoundSeeds {
    bindings: TokenStream,
    with_bump: TokenStream,
}

fn bind_seeds(
    seeds: &PdaSeeds,
    field_ident: &syn::Ident,
    tag: &str,
    bump_array: &syn::Ident,
) -> BoundSeeds {
    match seeds {
        PdaSeeds::List(array) => {
            let bindings: Vec<TokenStream> = array
                .elems
                .iter()
                .enumerate()
                .map(|(i, expr)| {
                    let ident = format_ident!("{}_{}_{}", tag, field_ident, i);
                    seed_binding_tokens(expr, &ident)
                })
                .collect();
            let refs: Vec<TokenStream> = (0..array.elems.len())
                .map(|i| {
                    let ident = format_ident!("{}_{}_{}", tag, field_ident, i);
                    quote! { naclac_lang::prelude::AsRefByteSlice::as_ref_byte_slice(&#ident) }
                })
                .collect();
            BoundSeeds {
                bindings: quote! { #(#bindings)* },
                with_bump: quote! { [ #(#refs,)* &#bump_array[..] ] },
            }
        }
        PdaSeeds::Typed(call) => {
            let set = format_ident!("{}_{}_set", tag, field_ident);
            let (arg_bindings, call) =
                typed_seeds_call(call, &format_ident!("{}_{}", tag, field_ident));
            BoundSeeds {
                bindings: quote! {
                    #arg_bindings
                    let #set = #call;
                },
                with_bump: quote! { #set.as_slices_with_bump(&#bump_array) },
            }
        }
    }
}

/// Binds `__signer_seeds: &[CpiSigner]`, the field's own PDA signer (empty when
/// the field has no `seeds`), on both runtimes.
pub(super) fn signer_seeds_tokens(field: &ParsedField) -> TokenStream {
    let Some(seeds) = &field.pda_seed else {
        return quote! {
            let __signer_seeds: &[naclac_lang::prelude::CpiSigner] = &[];
        };
    };
    let bump_array = format_ident!("__expected_bump_arr");
    let BoundSeeds {
        bindings,
        with_bump,
    } = bind_seeds(seeds, &field.ident, "__seed", &bump_array);

    quote! {
        let #bump_array = [expected_bump];
        #bindings
        let __signer_seed_set = naclac_lang::prelude::SignerSeeds::new(#with_bump);
        let __signer = [__signer_seed_set.signer()];
        let __signer_seeds: &[naclac_lang::prelude::CpiSigner] = &__signer;
    }
}

/// Binds `create_signer_seeds`: own PDA signer plus PDA payer's signer.
/// Must follow `signer_seeds_tokens(field)`.
pub(super) fn create_signer_seeds_tokens(
    field: &ParsedField,
    payer: Option<&ParsedField>,
) -> TokenStream {
    let own = field
        .pda_seed
        .is_some()
        .then(|| quote! { __signer_seed_set.signer(), });
    let (payer_bindings, payer_signer) = match payer.filter(|payer| payer.pda_seed.is_some()) {
        Some(payer) => (
            payer_signer_seeds_tokens(payer),
            quote! { __payer_seed_set.signer(), },
        ),
        None => (quote! {}, quote! {}),
    };
    quote! {
        #payer_bindings
        let create_signer_seeds: &[naclac_lang::prelude::CpiSigner] = &[#own #payer_signer];
    }
}

/// The bindings and the `CpiSigner` of `field`, a PDA that signs for another account's creation.
/// `None` when it has no `seeds`. Relies on `load_order` loading it before the created field.
pub(crate) fn loaded_signer(field: &ParsedField) -> Option<(TokenStream, TokenStream)> {
    let seeds = field.pda_seed.as_ref()?;
    let bump_local = format_ident!("__bump_{}", field.ident);
    let bump_array = format_ident!("__authority_bump_arr_{}", field.ident);
    let set = format_ident!("__authority_seed_set_{}", field.ident);
    let BoundSeeds {
        bindings,
        with_bump,
    } = bind_seeds(seeds, &field.ident, "__authority_seed", &bump_array);
    let bindings = quote! {
        let #bump_array = [#bump_local];
        #bindings
        let #set = naclac_lang::prelude::SignerSeeds::new(#with_bump);
    };
    Some((bindings, quote! { #set.signer() }))
}

/// Binds `__payer_signer_seeds` from a PDA payer's `__bump_<field>`.
/// Relies on `load_order` loading the payer before the created field.
pub(super) fn payer_signer_seeds_tokens(payer_field: &ParsedField) -> TokenStream {
    let seeds = match &payer_field.pda_seed {
        Some(seeds) => seeds,
        None => {
            return quote! {
                let __payer_signer_seeds: &[naclac_lang::prelude::CpiSigner] = &[];
            };
        }
    };
    let bump_local = format_ident!("__bump_{}", payer_field.ident);

    let bump_array = format_ident!("__payer_bump_arr");
    let BoundSeeds {
        bindings,
        with_bump,
    } = bind_seeds(seeds, &payer_field.ident, "__payer_seed", &bump_array);

    quote! {
        let #bump_array = [#bump_local];
        #bindings
        let __payer_seed_set = naclac_lang::prelude::SignerSeeds::new(#with_bump);
        let __payer_signer = [__payer_seed_set.signer()];
        let __payer_signer_seeds: &[naclac_lang::prelude::CpiSigner] = &__payer_signer;
    }
}
