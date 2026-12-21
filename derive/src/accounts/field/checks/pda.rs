//! The `seeds = [...]` / `bump` check of a field: derives the expected PDA
//! (in a `const` the compiler evaluates when no seed or program id names a
//! runtime value, else at runtime) and compares it with the field's account.

use {
    super::seeds::{mentions_any_name, seed_slice_tokens},
    crate::accounts::field::parser::{ParsedField, PdaBump, PdaSeeds},
    proc_macro2::TokenStream,
    quote::{format_ident, quote},
};

const HASH_ONLY_INELIGIBLE_MSG: &str =
    "Naclac Error: this existing PDA field has no bump, and its type can't discover one. Use \
     Account<T>/InterfaceAccount<T>, or write `bump` (canonical search) or `bump = <value>`.";

const CONST_SEEDS_EXPLICIT_BUMP_MSG: &str =
    "Naclac Error: every seed of this PDA is a constant, so its bump is found at compile time. \
     Write a bare `bump` instead of `bump = <value>`.";

/// Matches literal `UncheckedAccount` for early spanned errors; aliases are
/// caught later by the `OWNER_VALIDATED` assertion.
fn names_unchecked_type(ty: &syn::Type) -> bool {
    crate::type_classify::is_exactly(ty, "UncheckedAccount")
}

/// Which phase of a field's checks the PDA check belongs to.
pub(super) enum PdaChecks {
    /// Runs before the account is loaded: the field is being `init`ed.
    Metadata(TokenStream),
    /// Runs after the account is loaded.
    Constraint(TokenStream),
}

struct Creation {
    logic: TokenStream,
    /// True when `logic` already proved the account matches the derived PDA.
    skip_address_check: bool,
}

fn actual_address_ref() -> TokenStream {
    quote! {
        #[cfg(not(feature = "solana"))]
        let __actual_address: &naclac_lang::prelude::Address =
            naclac_lang::prelude::Address::from_address_ref(info.view.address());
        #[cfg(feature = "solana")]
        let __actual_address_owned: naclac_lang::prelude::Address = (info).address();
        #[cfg(feature = "solana")]
        let __actual_address: &naclac_lang::prelude::Address = &__actual_address_owned;
    }
}

fn pda_program_ref(field: &ParsedField) -> TokenStream {
    if let Some(prog_expr) = &field.pda_program {
        quote! {
            let __pda_program_owned = naclac_lang::prelude::ToAddress::address(&#prog_expr);
            let __pda_program: &naclac_lang::prelude::Address = &__pda_program_owned;
        }
    } else {
        quote! {
            #[cfg(not(feature = "solana"))]
            let __pda_program: &naclac_lang::prelude::Address = program_id;
            #[cfg(feature = "solana")]
            let __pda_program_owned = naclac_lang::prelude::ToAddress::address(&program_id);
            #[cfg(feature = "solana")]
            let __pda_program: &naclac_lang::prelude::Address = &__pda_program_owned;
        }
    }
}

/// `expr` with any `&`, `.as_ref()` and `.as_bytes()` wrapper removed, which
/// `ConstSeed` makes redundant.
pub(in crate::accounts) fn peeled_seed_root(expr: &syn::Expr) -> &syn::Expr {
    match expr {
        syn::Expr::Reference(reference) => peeled_seed_root(&reference.expr),
        syn::Expr::MethodCall(call)
            if call.args.is_empty()
                && call.turbofish.is_none()
                && (call.method == "as_ref" || call.method == "as_bytes") =>
        {
            peeled_seed_root(&call.receiver)
        }
        _ => expr,
    }
}

/// Returns `const` PDA initializer when no seed or program id names a runtime
/// value, or `None` otherwise. Typed `seeds` calls `__naclac_const_pda`.
fn const_pda(
    field: &ParsedField,
    pda_seeds: &PdaSeeds,
    runtime_names: &[String],
) -> Option<TokenStream> {
    let program = match &field.pda_program {
        None => quote! { crate::ID },
        Some(expr) if !mentions_any_name(expr, runtime_names) => quote! { #expr },
        Some(_) => return None,
    };
    match pda_seeds {
        PdaSeeds::List(seed_array) => {
            let seeds = seed_array
                .elems
                .iter()
                .map(|elem| {
                    (!mentions_any_name(elem, runtime_names)).then(|| {
                        let root = peeled_seed_root(elem);
                        quote! { &naclac_lang::prelude::ConstSeed(#root).bytes() }
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(quote! {
                naclac_lang::prelude::find_program_address_const(&[ #(#seeds),* ], &#program)
            })
        }
        PdaSeeds::Typed(call) => {
            if call
                .args
                .iter()
                .any(|arg| mentions_any_name(arg, runtime_names))
            {
                return None;
            }
            let syn::Expr::Path(function) = &*call.func else {
                return None;
            };
            let mut const_function = function.clone();
            const_function.path.segments.last_mut()?.ident = format_ident!("__naclac_const_pda");
            let args = call.args.iter();
            Some(quote! { #const_function(#(#args,)* &#program) })
        }
    }
}

fn precomputed_creation(field: &ParsedField, initializer: &TokenStream) -> Creation {
    let pda_const = format_ident!("__NACLAC_PDA_{}", field.index);
    let logic = quote! {
        const #pda_const: (naclac_lang::prelude::Address, u8) = #initializer;
        let expected_pda = #pda_const.0;
        let expected_bump = #pda_const.1;
    };
    Creation {
        logic,
        skip_address_check: false,
    }
}

fn dynamic_creation(field: &ParsedField, pda_seeds: &PdaSeeds) -> Creation {
    let idx = field.index;
    let field_ident = &field.ident;
    let pda_program_ref = pda_program_ref(field);
    let actual_address_ref = actual_address_ref();

    // Each seed is bound to a local first to avoid temporary-drop errors (E0716).
    let (seed_bindings, seeds_slice) = seed_slice_tokens(pda_seeds, field_ident, "__seed");

    let mut bump_expr = quote! {};
    let mut find_pda_error: Option<String> = None;
    let mut use_explicit_bump = false;
    let mut use_manual_search = false;
    let mut use_hash_only_search = false;
    let mut use_stored_or_searched_bump = false;

    match &field.pda_bump {
        Some(PdaBump::Auto) if field.init_config.is_none() && !names_unchecked_type(&field.ty) => {
            use_stored_or_searched_bump = true;
        }
        Some(PdaBump::Auto) => {
            use_manual_search = true;
        }
        Some(PdaBump::Explicit(parsed_bump_expr)) => {
            bump_expr = quote! { (#parsed_bump_expr) };
            use_explicit_bump = true;
        }
        None if field.init_config.is_some() => {
            find_pda_error = Some(
                "Naclac Error: `init` under seeds unknown at compile time needs `bump` \
                 (canonical search). Example: #[account(init, seeds = [...], bump)]"
                    .to_string(),
            );
        }
        None => {
            if names_unchecked_type(&field.ty) {
                find_pda_error = Some(HASH_ONLY_INELIGIBLE_MSG.to_string());
            } else {
                use_hash_only_search = true;
            }
        }
    }

    let logic = if let Some(msg) = &find_pda_error {
        quote! {
            compile_error!(#msg);
            let expected_bump = 0u8;
        }
    } else if use_stored_or_searched_bump {
        let ty = &field.ty;
        quote! {
            const _: () = assert!(
                <#ty as naclac_lang::prelude::NaclacAccount>::OWNER_VALIDATED,
                #HASH_ONLY_INELIGIBLE_MSG
            );
            #seed_bindings
            #pda_program_ref
            #actual_address_ref
            let __seeds: &[&[u8]] = #seeds_slice;
            let (expected_pda, expected_bump) =
                match naclac_lang::prelude::NaclacAccount::stored_bump(&#field_ident) {
                    Some(__stored) => (
                        naclac_lang::prelude::derive_program_address(
                            __seeds,
                            __stored,
                            __pda_program,
                        ),
                        __stored,
                    ),
                    None => (
                        *__actual_address,
                        naclac_lang::prelude::find_bump_for_address(
                            __seeds,
                            __pda_program,
                            __actual_address,
                        )
                        .ok_or(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx))?,
                    ),
                };
        }
    } else if use_hash_only_search {
        let ty = &field.ty;
        quote! {
            const _: () = assert!(
                <#ty as naclac_lang::prelude::NaclacAccount>::OWNER_VALIDATED,
                #HASH_ONLY_INELIGIBLE_MSG
            );
            #seed_bindings
            #pda_program_ref
            #actual_address_ref
            let __seeds: &[&[u8]] = #seeds_slice;
            let expected_bump = naclac_lang::prelude::find_bump_for_address(
                __seeds,
                __pda_program,
                __actual_address,
            )
            .ok_or(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx))?;
        }
    } else if use_manual_search {
        quote! {
            #seed_bindings
            #pda_program_ref
            #actual_address_ref
            let __seeds: &[&[u8]] = #seeds_slice;
            let expected_bump = naclac_lang::prelude::verify_canonical_address(
                __seeds,
                __pda_program,
                __actual_address,
            )
            .ok_or(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx))?;
        }
    } else {
        // Explicit bump skips canonical-bump verification.
        quote! {
            #seed_bindings
            let expected_bump = #bump_expr;
            #pda_program_ref
            #actual_address_ref
            let __seeds: &[&[u8]] = #seeds_slice;
            if *__actual_address
                != naclac_lang::prelude::derive_program_address(
                    __seeds,
                    expected_bump,
                    __pda_program,
                )
            {
                return Err(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx));
            }
        }
    };

    Creation {
        logic,
        skip_address_check: find_pda_error.is_some()
            || use_hash_only_search
            || use_manual_search
            || use_explicit_bump,
    }
}

/// Asserts `SeedsFor<X>` for typed `seeds = T::seeds(..)` on
/// `Account<X>`/`InterfaceAccount<X>`. Aliases hiding the wrapper are skipped.
fn seeds_type_check(field: &ParsedField, pda_seeds: &PdaSeeds) -> TokenStream {
    let PdaSeeds::Typed(call) = pda_seeds else {
        return quote! {};
    };
    let wrapper = crate::type_classify::unboxed(&field.ty);
    if !(crate::type_classify::is_exactly(wrapper, "Account")
        || crate::type_classify::is_exactly(wrapper, "InterfaceAccount"))
    {
        return quote! {};
    }
    let (Some(account), syn::Expr::Path(function)) = (
        crate::type_classify::first_generic_type(wrapper),
        &*call.func,
    ) else {
        return quote! {};
    };
    let mut seeds_type = function.clone();
    seeds_type.path.segments.pop();
    seeds_type.path.segments.pop_punct();
    quote! {
        const _: bool = <#seeds_type as naclac_lang::prelude::SeedsFor<#account>>::VALID;
    }
}

/// Returns the PDA check for `field`, or `None` if it has no `seeds`/`bump`.
/// Error paths emit placeholder bump locals so downstream code still compiles.
pub(super) fn pda_checks(field: &ParsedField, runtime_names: &[String]) -> Option<PdaChecks> {
    let Some(seeds) = &field.pda_seed else {
        if field.pda_bump.is_some() {
            return Some(PdaChecks::Constraint(quote! {
                compile_error!("Naclac Error: `bump` needs `seeds = [...]` on the same field, \
                                as there is no PDA to verify without them. Example: \
                                #[account(seeds = [...], bump)]");
            }));
        }
        return None;
    };

    if field.init_config.is_some() && matches!(field.pda_bump, Some(PdaBump::Explicit(_))) {
        let error = syn::Error::new_spanned(
            &field.ident,
            "Naclac Error: `init` takes a bare `bump`, not `bump = <expr>`.",
        )
        .to_compile_error();
        let bump_cap = format_ident!("__bump_{}", field.ident);
        return Some(PdaChecks::Metadata(quote! {
            #error
            let expected_bump = 0u8;
            let #bump_cap = expected_bump;
        }));
    }

    let idx = field.index;
    let field_ident = &field.ident;
    let bump_cap = format_ident!("__bump_{}", field_ident);
    let actual_address_ref = actual_address_ref();

    let precomputed = const_pda(field, seeds, runtime_names);
    if precomputed.is_some() && matches!(field.pda_bump, Some(PdaBump::Explicit(_))) {
        let error =
            syn::Error::new_spanned(&field.ident, CONST_SEEDS_EXPLICIT_BUMP_MSG).to_compile_error();
        return Some(PdaChecks::Constraint(quote! {
            #error
            let expected_bump = 0u8;
            let #bump_cap = expected_bump;
        }));
    }

    let creation = match precomputed {
        Some(initializer) => precomputed_creation(field, &initializer),
        None => dynamic_creation(field, seeds),
    };
    let Creation {
        logic,
        skip_address_check,
    } = creation;
    let type_check = seeds_type_check(field, seeds);

    if field.init_config.is_none() {
        if skip_address_check {
            Some(PdaChecks::Constraint(quote! {
                #type_check
                #logic
                let #bump_cap = expected_bump;
            }))
        } else {
            Some(PdaChecks::Constraint(quote! {
                #type_check
                #logic
                #[cfg(not(feature = "solana"))]
                {
                    #actual_address_ref
                    if *__actual_address != expected_pda {
                        return Err(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx));
                    }
                }
                #[cfg(feature = "solana")]
                {
                    if (#field_ident).address() != naclac_lang::prelude::ToAddress::address(&expected_pda) {
                        return Err(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx));
                    }
                }
                let #bump_cap = expected_bump;
            }))
        }
    } else if skip_address_check {
        Some(PdaChecks::Metadata(quote! {
            #type_check
            #logic
            let #bump_cap = expected_bump;
        }))
    } else {
        Some(PdaChecks::Metadata(quote! {
            #type_check
            #logic
            #[cfg(not(feature = "solana"))]
            {
                #actual_address_ref
                if *__actual_address != expected_pda {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx));
                }
            }
            #[cfg(feature = "solana")]
            {
                let __key = (info).address();
                if __key != naclac_lang::prelude::ToAddress::address(&expected_pda) {
                    return Err(naclac_lang::prelude::NaclacError::ConstraintSeeds.err(#idx));
                }
            }
            let #bump_cap = expected_bump;
        }))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/checks/pda.rs"]
mod tests;
