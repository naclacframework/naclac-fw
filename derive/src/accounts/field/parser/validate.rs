//! Validates the combinations of keys read into `RawAttrs` (mutually exclusive
//! creation modes, `payer` with `init`, `realloc` with its payer, and so on),
//! fills the implicit program address, and builds the `ParsedField`.

use {
    super::{attrs::RawAttrs, InitConfig, ParsedField, ReallocConfig, ReallocSpace},
    crate::accounts::field::builtin_namespaces,
    syn::{Ident, Type},
};

/// True if any doc-comment line on the field starts with `SAFETY:`.
pub(crate) fn has_safety_doc_comment(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("doc") {
            return false;
        }
        let syn::Meta::NameValue(nv) = &attr.meta else {
            return false;
        };
        let syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(s),
            ..
        }) = &nv.value
        else {
            return false;
        };
        s.value().trim_start().starts_with("SAFETY:")
    })
}

/// Leaves one slot for the bump under `MAX_PDA_SEEDS` (16).
const MAX_LIST_SEEDS: usize = 15;

const MAX_PDA_SEED_LEN: usize = 32;

/// Rejects `seeds = [...]` lists over `MAX_LIST_SEEDS` or literal seeds over 32 bytes.
fn check_seed_limits(seed_array: &syn::ExprArray) -> syn::Result<()> {
    if seed_array.elems.len() > MAX_LIST_SEEDS {
        return Err(syn::Error::new_spanned(
            seed_array,
            format!(
                "Naclac Error: `seeds` lists {} seeds, but a PDA takes at most {MAX_LIST_SEEDS} \
                 besides the bump. Remove some or combine them into one seed.",
                seed_array.elems.len()
            ),
        ));
    }
    for elem in &seed_array.elems {
        let syn::Expr::Lit(syn::ExprLit { lit, .. }) = elem else {
            continue;
        };
        let len = match lit {
            syn::Lit::ByteStr(bytes) => bytes.value().len(),
            syn::Lit::Str(text) => text.value().len(),
            _ => continue,
        };
        if len > MAX_PDA_SEED_LEN {
            return Err(syn::Error::new_spanned(
                elem,
                format!(
                    "Naclac Error: this seed is {len} bytes, but a PDA seed is at most \
                     {MAX_PDA_SEED_LEN}. Shorten it or hash it down to 32 bytes."
                ),
            ));
        }
    }
    Ok(())
}

/// Rejects what this program can't do to an account the System Program owns.
fn check_system_account(raw: &RawAttrs, ident: &Ident) -> syn::Result<()> {
    let unsupported = [
        ("init", raw.is_init),
        ("init_if_needed", raw.is_init_if_needed),
        ("init_unchecked", raw.is_init_unchecked),
        ("close", raw.close_destination.is_some()),
        ("realloc", raw.realloc_space.is_some()),
        ("owner", raw.owner.is_some()),
    ];
    match unsupported.iter().find(|(_, written)| *written) {
        Some((key, _)) => Err(syn::Error::new_spanned(
            ident,
            format!(
                "Naclac Error: `{key}` can't be used on a `SystemAccount`: the System Program \
                 owns it, not this program. Remove it."
            ),
        )),
        None => Ok(()),
    }
}

/// Rejects what a `Migration` field can't be combined with, and requires the payer of its resize.
fn check_migration(raw: &RawAttrs, ident: &Ident) -> syn::Result<()> {
    let unsupported = [
        ("init", raw.is_init),
        ("init_if_needed", raw.is_init_if_needed),
        ("init_unchecked", raw.is_init_unchecked),
        ("close", raw.close_destination.is_some()),
        ("dup", raw.is_dup),
        ("unsafe(alias)", raw.is_alias),
        ("owner", raw.owner.is_some()),
        ("realloc::any_of", raw.realloc_any_of.is_some()),
    ];
    if let Some((key, _)) = unsupported.iter().find(|(_, written)| *written) {
        return Err(syn::Error::new_spanned(
            ident,
            format!(
                "Naclac Error: `{key}` can't be used on a `Migration` field, which upgrades an \
                 existing account of this program. Remove it."
            ),
        ));
    }
    if let Some(constraint) = raw
        .plugin_constraints
        .iter()
        .find(|constraint| builtin_namespaces::of(constraint).is_some())
    {
        return Err(syn::Error::new_spanned(
            &constraint.namespace,
            "Naclac Error: token and mint constraints can't be used on a `Migration` field: the \
             account belongs to this program. Remove them.",
        ));
    }
    if !raw.is_mut || raw.realloc_payer.is_none() {
        return Err(syn::Error::new_spanned(
            ident,
            "Naclac Error: a `Migration` field resizes the account to its new type, so it needs \
             `mut` and `realloc::payer = <account>`.",
        ));
    }
    Ok(())
}

pub(super) fn finish(
    raw: RawAttrs,
    idx: usize,
    ident: Ident,
    ty: Type,
    is_optional: bool,
    field_attrs: &[syn::Attribute],
) -> syn::Result<ParsedField> {
    if crate::type_classify::is_exactly(&ty, "SystemAccount") {
        check_system_account(&raw, &ident)?;
    }
    let mut migrated_space: Option<syn::Expr> = None;
    if let Some((_, new)) = crate::type_classify::migration_types(&ty) {
        check_migration(&raw, &ident)?;
        migrated_space = Some(syn::parse_quote! { <#new>::SPACE });
    }
    let RawAttrs {
        is_signer,
        is_mut,
        is_alias,
        is_dup,
        is_executable,
        is_rent_exempt,
        pda_program,
        pda_seed,
        pda_bump,
        is_init,
        is_init_if_needed,
        is_init_unchecked,
        close_destination,
        init_payer,
        init_space,
        realloc_space,
        realloc_any_of,
        realloc_grow_only,
        realloc_grow_only_path,
        realloc_payer,
        relations,
        owner,
        owner_error,
        address,
        address_error,
        extra_accounts,
        plugin_constraints,
    } = raw;
    let mut init_config = None;
    let mut realloc = None;

    if let Some(super::PdaSeeds::List(seed_array)) = &pda_seed {
        check_seed_limits(seed_array)?;
    }

    if is_dup {
        if is_alias {
            return Err(syn::Error::new_spanned(
                &ident,
                "Naclac Error: `dup` and `unsafe(alias)` are mutually exclusive; `dup` is for \
                 read-only fields, `unsafe(alias)` for `mut` fields.",
            ));
        }
        if is_mut
            || close_destination.is_some()
            || realloc_space.is_some()
            || realloc_any_of.is_some()
        {
            return Err(syn::Error::new_spanned(
                &ident,
                "Naclac Error: a `dup` field is read-only, so it cannot be `mut`, `init`, \
                 `close` or `realloc`. Use `unsafe(alias)` for a mutable duplicate.",
            ));
        }
        if !has_safety_doc_comment(field_attrs) {
            return Err(syn::Error::new_spanned(
                &ident,
                "Naclac Error: `dup` lets this field repeat another account. Add a `/// SAFETY: \
                 ...` doc comment above the field explaining why that is safe.",
            ));
        }
    }

    if [is_init, is_init_if_needed, is_init_unchecked]
        .iter()
        .filter(|b| **b)
        .count()
        > 1
    {
        return Err(syn::Error::new_spanned(
            &ident,
            "Naclac Error: `init`, `init_if_needed` and `init_unchecked` are mutually \
             exclusive; use one.",
        ));
    }

    match (
        is_init || is_init_if_needed || is_init_unchecked,
        init_payer,
    ) {
        (true, Some(payer)) => {
            init_config = Some(InitConfig {
                payer,
                space: init_space,
            });
        }
        (true, None) => {
            return Err(syn::Error::new_spanned(
                &ident,
                "Naclac Error: `init`/`init_if_needed`/`init_unchecked` requires `payer = \
                 <account>` on the same field.",
            ));
        }
        (false, Some(_)) => {
            return Err(syn::Error::new_spanned(
                &ident,
                "Naclac Error: `payer = ...` needs `init`, `init_if_needed` or `init_unchecked` \
                 on the same field.",
            ));
        }
        (false, None) => {}
    }
    if is_init_unchecked {
        if let Some(message) = builtin_namespaces::init_unchecked_error(&plugin_constraints) {
            return Err(syn::Error::new_spanned(&ident, message));
        }
    }
    let realloc_space_variant = match (realloc_space, realloc_any_of) {
        (Some(_), Some(_)) => {
            return Err(syn::Error::new_spanned(
                &ident,
                "Naclac Error: `realloc = <expr>` and `realloc::any_of = [...]` are mutually \
                     exclusive on the same field.",
            ));
        }
        (Some(expr), None) => Some(ReallocSpace::Expr(expr)),
        (None, Some(types)) => Some(ReallocSpace::AnyOf(types)),
        (None, None) => migrated_space.map(ReallocSpace::Expr),
    };
    if matches!(realloc_space_variant, Some(ReallocSpace::AnyOf(_)))
        && !crate::type_classify::is_exactly(&ty, "UncheckedAccount")
    {
        return Err(syn::Error::new_spanned(
            &ty,
            "Naclac Error: `realloc::any_of` reads the account's raw bytes, so the field must be \
             `UncheckedAccount`. On a typed account use `realloc = <expr>`.",
        ));
    }
    if let Some(path) = &realloc_grow_only_path {
        if !matches!(realloc_space_variant, Some(ReallocSpace::AnyOf(_))) {
            return Err(syn::Error::new_spanned(
                path,
                "Naclac Error: `realloc::grow_only` only applies with `realloc::any_of = \
                 [...]`; a plain `realloc = <expr>` already controls its direction.",
            ));
        }
    }
    match (realloc_space_variant, realloc_payer) {
        (Some(space), Some(payer)) => {
            realloc = Some(ReallocConfig {
                space,
                payer,
                grow_only: realloc_grow_only,
            });
        }
        (Some(_), None) => {
            return Err(syn::Error::new_spanned(
                &ident,
                "Naclac Error: `realloc = <expr>` / `realloc::any_of = [...]` requires \
                 `realloc::payer = <account>` on the same field.",
            ));
        }
        (None, Some(payer)) => {
            return Err(syn::Error::new_spanned(
                payer,
                "Naclac Error: `realloc::payer` does nothing without `realloc = <expr>` or \
                 `realloc::any_of = [...]` on the same field. Add one of them, or remove it.",
            ));
        }
        (None, None) => {}
    }

    if close_destination.is_some() && realloc.is_some() {
        return Err(syn::Error::new_spanned(
            &ident,
            "Naclac Error: `close` and `realloc` can't be used on the same field: closing deletes \
             the account, so its new size is never used. Remove one of them.",
        ));
    }

    // Creation always signs as this program, so `seeds::program` cannot be combined.
    if (is_init || is_init_if_needed || is_init_unchecked) && pda_program.is_some() {
        return Err(syn::Error::new_spanned(
            &ident,
            "Naclac Error: `init`/`init_if_needed`/`init_unchecked` can't be combined with \
             `seeds::program`, as creation always signs as this program. Remove \
             `seeds::program`.",
        ));
    }

    let address_written = address.is_some();
    let mut final_address = address;
    if final_address.is_none() {
        if crate::type_classify::is_exactly(&ty, "Program") {
            let builtin = builtin_namespaces::PROGRAM_ADDRESSES
                .iter()
                .find(|(marker, _)| crate::type_classify::inner_is(&ty, marker));
            if let Some((_, address)) = builtin {
                final_address = Some(syn::parse_str(address)?);
            } else if crate::type_classify::inner_is(&ty, "System") {
                final_address = Some(syn::parse_str("naclac_lang::prelude::SYSTEM_PROGRAM_ID")?);
            }
        } else if crate::type_classify::is_exactly(&ty, "Rent") {
            final_address = Some(syn::parse_str("naclac_lang::prelude::RENT_SYSVAR_ID")?);
        }
    }

    if crate::type_classify::is_exactly(&ty, "UncheckedAccount")
        && !has_safety_doc_comment(field_attrs)
    {
        return Err(syn::Error::new_spanned(
            &ident,
            "Naclac Error: `UncheckedAccount` fields get no automatic validation. Add a \
             `/// SAFETY: ...` doc comment above the field explaining why that is safe.",
        ));
    }

    Ok(ParsedField {
        ident,
        group: None,
        ty,
        is_optional,
        is_signer,
        is_mut,
        is_alias,
        is_dup,
        is_executable,
        is_rent_exempt,
        pda_program,
        pda_seed,
        pda_bump,
        init_config,
        is_init_if_needed,
        is_init_unchecked,
        close_destination,
        relations,
        owner,
        owner_error,
        address: final_address,
        address_error,
        address_written,
        realloc,
        extra_accounts,
        plugin_constraints,
        index: idx,
        has_safety_doc: has_safety_doc_comment(field_attrs),
        parse_error: None,
    })
}
