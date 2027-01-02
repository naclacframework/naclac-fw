//! Builtin constraint namespaces (`token`, `mint`, `associated_token`).
//! Unlisted namespaces resolve in the program's own scope.

pub(crate) mod creation;
pub(crate) mod extensions;

use {
    crate::accounts::field::parser::{
        no_keys, no_own_error, not_a_key, Key, ParsedField, PluginConstraint,
    },
    extensions::{is_none, Extension, Target, Value, MINT_EXTENSIONS, TOKEN_EXTENSIONS},
    proc_macro2::{Ident, TokenStream},
    quote::{format_ident, quote},
};

pub(crate) struct Namespace {
    pub name: &'static str,
    /// Where its `Args`, `Constraint` and `RULES` are.
    pub path: &'static str,
    pub keys: &'static [&'static str],
    /// A key that is not a constraint but a likely slip, with the hint added
    /// to the error.
    pub key_hint: Option<(&'static str, &'static str)>,
    /// The Token-2022 extensions whose keys it takes besides `keys`.
    pub extensions: &'static [Extension],
    /// Added to the error for a key it does not have.
    pub extensions_hint: &'static str,
    pub check: Check,
    pub create: Option<Create>,
    /// The PDA the address of a field using this namespace is derived at, for
    /// the IDL.
    #[cfg(feature = "idl-build")]
    pub idl_pda: Option<IdlPda>,
}

/// The PDA a namespace's accounts are derived at, as the IDL describes it.
#[cfg(feature = "idl-build")]
pub(crate) struct IdlPda {
    /// A field is this PDA when one of these keys is written on it.
    pub trigger: &'static [&'static str],
    pub seeds: &'static [IdlPdaSeed],
    /// Path to the id of the program the PDA is derived against.
    pub program: &'static str,
}

#[cfg(feature = "idl-build")]
pub(crate) enum IdlPdaSeed {
    /// The value written for this key.
    Key(&'static str),
    /// The field that fills this program (see [`Filled`]).
    Filled(&'static Filled),
}

/// When and with what a namespace checks a field after it is loaded.
pub(crate) struct Check {
    pub when: CheckWhen,
    /// The check runs when one of these keys is written, or a token program in
    /// one of `token_program_from`.
    pub trigger: &'static [&'static str],
    /// Keys required together on existing accounts; first missing errors.
    pub together: &'static [Required],
    pub filled: &'static [&'static Filled],
    /// The namespaces whose written `token_program` runs this check on its own.
    /// Each must describe the same kind of account as this one. When not empty,
    /// a token program written in any namespace is passed to the check.
    pub token_program_from: &'static [&'static str],
    /// The `NaclacError` the check fails with for each key alone. Only these keys take `@ Error`,
    /// besides the extension keys.
    pub errors: &'static [(&'static str, &'static str)],
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum CheckWhen {
    /// On an existing account and on an `init_if_needed` one.
    UnlessCreated,
    /// Only on an account that is not `init` / `init_if_needed`.
    OnlyExisting,
}

/// How a namespace creates an `init` / `init_if_needed` field's account.
pub(crate) struct Create {
    pub by: CreatedBy,
    /// The namespace creates the account only when this key is written.
    pub trigger: &'static str,
    /// Checked in order; the first one missing is a compile error.
    pub required: &'static [Required],
    pub filled: &'static [&'static Filled],
    /// Keys that only an account already in use can have an address for.
    pub only_existing: &'static [&'static str],
    /// Keys forbidden on creation; `{field}` is replaced by the field name.
    pub forbidden: &'static [Required],
    /// `Some(msg)`: `extra_accounts` allowed on `init_if_needed` only; else `msg`.
    pub extra_accounts: Option<&'static str>,
    pub rejects_init_unchecked: Option<&'static str>,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum CreatedBy {
    /// The derive creates the account through the system program
    /// (`AccountConstraintInit`).
    Derive,
    /// The program the namespace calls creates it (`AccountConstraintCreate`).
    Program,
}

pub(crate) struct Required {
    pub key: &'static str,
    pub message: &'static str,
}

/// Key defaulted from the sole struct field matching `from` if not written.
pub(crate) struct Filled {
    pub key: &'static str,
    pub from: &'static [&'static str],
    /// The error when no field fills it.
    pub missing: &'static str,
    /// The error when several fields could fill it, `{fields}` replaced by
    /// their names.
    pub ambiguous: &'static str,
}

/// One field names its token program at most once, in whichever namespace.
pub(crate) const TOKEN_PROGRAM_KEY: &str = "token_program";

const TOKEN_PROGRAM_TWICE: &str = "Naclac Error: this field names its token program more than \
     once; keep a single `token_program` key.";

const TOKEN_PROGRAM: Filled = Filled {
    key: TOKEN_PROGRAM_KEY,
    from: &["Token", "Token2022", "TokenInterface"],
    missing: "Naclac Error: this `init` needs a token program: add a `Program<Token>` field, or \
              name one with `token_program` in `token`, `mint` or `associated_token`.",
    ambiguous: "Naclac Error: more than one field could be this account's token program \
                ({fields}); choose one with `token_program` in `token`, `mint` or \
                `associated_token`.",
};

const TOKEN_PROGRAM_NOT_A_FIELD: &str = "Naclac Error: the token program must name a field of \
                                         this struct, e.g. `token_program` for `token_program: \
                                         Program<Token>`.";

const ASSOCIATED_TOKEN_PROGRAM: Filled = Filled {
    key: "associated_token_program",
    from: &["AssociatedToken"],
    missing: "Naclac Error: associated-token `init` needs a `Program<AssociatedToken>` field in \
              the Accounts struct.",
    ambiguous: "Naclac Error: more than one `Program<AssociatedToken>` field ({fields}); an \
                Accounts struct declares only one.",
};

const TOKEN_PROGRAM_HINT: Option<(&str, &str)> = Some((
    "program",
    " Write `token_program` to name the token program.",
));

const ASSOCIATED_TOKEN_PROGRAM_ID_PATH: &str = "naclac_lang::prelude::ASSOCIATED_TOKEN_PROGRAM_ID";

const ATA_AUTHORITY_MISSING: &str =
    "Naclac Error: `associated_token` needs `authority` next to `mint`.";

pub(crate) const NAMESPACES: &[Namespace] = &[
    Namespace {
        name: "token",
        path: "naclac_lang::token_constraints::token",
        keys: &[
            "mint",
            "authority",
            "delegate",
            "close_authority",
            "token_program",
        ],
        key_hint: TOKEN_PROGRAM_HINT,
        extensions: TOKEN_EXTENSIONS,
        extensions_hint: " An extension's key works too: `immutable_owner`.",
        #[cfg(feature = "idl-build")]
        idl_pda: None,
        check: Check {
            when: CheckWhen::UnlessCreated,
            trigger: &["mint", "authority", "delegate", "close_authority"],
            together: &[],
            filled: &[],
            token_program_from: &["token", "associated_token"],
            errors: &[
                ("mint", "ConstraintTokenMint"),
                ("authority", "ConstraintTokenAuthority"),
                ("delegate", "ConstraintTokenDelegate"),
                ("close_authority", "ConstraintTokenCloseAuthority"),
                (TOKEN_PROGRAM_KEY, "ProgramIdMismatch"),
            ],
        },
        create: Some(Create {
            by: CreatedBy::Derive,
            trigger: "mint",
            required: &[Required {
                key: "authority",
                message: "Naclac Error: `token` needs `authority` next to `mint`.",
            }],
            filled: &[&TOKEN_PROGRAM],
            only_existing: &["delegate", "close_authority"],
            forbidden: &[],
            extra_accounts: None,
            rejects_init_unchecked: None,
        }),
    },
    Namespace {
        name: "mint",
        path: "naclac_lang::token_constraints::mint",
        keys: &["decimals", "authority", "freeze_authority", "token_program"],
        key_hint: TOKEN_PROGRAM_HINT,
        extensions: MINT_EXTENSIONS,
        extensions_hint: " An extension's key works too, e.g. `metadata(..)`.",
        #[cfg(feature = "idl-build")]
        idl_pda: None,
        check: Check {
            when: CheckWhen::UnlessCreated,
            trigger: &["decimals", "authority", "freeze_authority"],
            together: &[],
            filled: &[],
            token_program_from: &["mint"],
            errors: &[
                ("decimals", "ConstraintMintDecimals"),
                ("authority", "ConstraintMintAuthority"),
                ("freeze_authority", "ConstraintMintFreezeAuthority"),
                (TOKEN_PROGRAM_KEY, "ProgramIdMismatch"),
            ],
        },
        create: Some(Create {
            by: CreatedBy::Derive,
            trigger: "decimals",
            required: &[Required {
                key: "authority",
                message: "Naclac Error: `mint` needs `authority` next to `decimals`.",
            }],
            filled: &[&TOKEN_PROGRAM],
            only_existing: &[],
            forbidden: &[],
            extra_accounts: None,
            rejects_init_unchecked: None,
        }),
    },
    Namespace {
        name: "associated_token",
        path: "naclac_lang::token_constraints::associated_token",
        keys: &["mint", "authority", "bump", "token_program"],
        key_hint: TOKEN_PROGRAM_HINT,
        extensions: &[],
        extensions_hint: "",
        #[cfg(feature = "idl-build")]
        idl_pda: Some(IdlPda {
            trigger: &["mint", "authority"],
            seeds: &[
                IdlPdaSeed::Key("authority"),
                IdlPdaSeed::Filled(&TOKEN_PROGRAM),
                IdlPdaSeed::Key("mint"),
            ],
            program: ASSOCIATED_TOKEN_PROGRAM_ID_PATH,
        }),
        check: Check {
            when: CheckWhen::OnlyExisting,
            trigger: &["mint", "authority"],
            together: &[
                Required {
                    key: "mint",
                    message: "Naclac Error: `associated_token` needs `mint` next to `authority`.",
                },
                Required {
                    key: "authority",
                    message: ATA_AUTHORITY_MISSING,
                },
            ],
            filled: &[&TOKEN_PROGRAM],
            token_program_from: &[],
            errors: &[
                ("mint", "ConstraintTokenMint"),
                ("authority", "ConstraintTokenAuthority"),
                (TOKEN_PROGRAM_KEY, "ConstraintOwner"),
            ],
        },
        create: Some(Create {
            by: CreatedBy::Program,
            trigger: "mint",
            required: &[Required {
                key: "authority",
                message: ATA_AUTHORITY_MISSING,
            }],
            filled: &[&TOKEN_PROGRAM, &ASSOCIATED_TOKEN_PROGRAM],
            only_existing: &[],
            forbidden: &[Required {
                key: "bump",
                message: "Naclac Error: `bump` of `associated_token` on `{field}` is never read: \
                          `init`/`init_if_needed` ATAs are verified by the Associated Token \
                          Program itself. Remove it.",
            }],
            extra_accounts: Some(
                "Naclac Error: `extra_accounts` on an associated-token `init` field requires \
                 `init_if_needed`; plain `init` doesn't support it.",
            ),
            rejects_init_unchecked: Some(
                "Naclac Error: `init_unchecked` isn't supported on `associated_token` \
                 fields, as the Associated Token Program creates the account. Use `init` or \
                 `init_if_needed`.",
            ),
        }),
    },
];

/// The namespaces a `Remaining` field accepts: each compares an item with
/// values that are the same for every item.
pub(crate) const REMAINING_ITEM_NAMESPACES: [&str; 2] = ["token", "mint"];

/// The error for `extra_accounts` on an `init` field that no namespace which
/// accepts them creates.
pub(crate) const EXTRA_ACCOUNTS_ELSEWHERE: &str =
    "Naclac Error: `extra_accounts` is only supported on an `init_if_needed` field with \
     `associated_token`; `mint`, `token` and plain `init` don't use it.";

/// The program id a `Program<T>` field must have, for the `T` naclac's
/// token crate defines.
pub(crate) const PROGRAM_ADDRESSES: &[(&str, &str)] = &[
    ("Token2022", "naclac_lang::prelude::TOKEN_2022_PROGRAM_ID"),
    ("Token", "naclac_lang::prelude::TOKEN_PROGRAM_ID"),
    ("AssociatedToken", ASSOCIATED_TOKEN_PROGRAM_ID_PATH),
];

pub(crate) fn namespace(name: &str) -> Option<&'static Namespace> {
    NAMESPACES.iter().find(|namespace| namespace.name == name)
}

/// The builtin namespace a constraint was written in, if any: a single
/// segment naming one of `NAMESPACES`.
pub(crate) fn of(constraint: &PluginConstraint) -> Option<&'static Namespace> {
    let segments = &constraint.namespace.segments;
    if segments.len() != 1 {
        return None;
    }
    namespace(&segments[0].ident.to_string())
}

/// Whether a constraint was written in a builtin namespace or in an extension of one.
pub(crate) fn is_builtin(constraint: &PluginConstraint) -> bool {
    let first = constraint.namespace.segments.first();
    first.is_some_and(|first| namespace(&first.ident.to_string()).is_some())
}

/// The keys of its own written in `namespace` on `field`, in the order written, except
/// the token program (which reaches a namespace only through `filled`).
pub(crate) fn written<'a>(
    field: &'a ParsedField,
    namespace: &Namespace,
) -> Vec<(&'a Ident, &'a syn::Expr)> {
    written_in(&field.plugin_constraints, namespace)
}

/// `written` for constraints read from a field that has no `ParsedField`.
pub(crate) fn written_in<'a>(
    constraints: &'a [PluginConstraint],
    namespace: &Namespace,
) -> Vec<(&'a Ident, &'a syn::Expr)> {
    constraints
        .iter()
        .filter(|constraint| of(constraint).is_some_and(|n| n.name == namespace.name))
        .filter(|constraint| constraint.key != TOKEN_PROGRAM_KEY)
        .filter(|constraint| !extensions::is_extension_key(constraint))
        .map(|constraint| (&constraint.key, &constraint.value))
        .collect()
}

fn has(written: &[(&Ident, &syn::Expr)], key: &str) -> bool {
    written.iter().any(|(written_key, _)| *written_key == key)
}

/// The token program written on `field` in any builtin namespace.
pub(crate) fn written_token_program(field: &ParsedField) -> Option<&syn::Expr> {
    written_token_program_in(&field.plugin_constraints)
}

/// The index of the field a written token program names, or the compile
/// error when it names no field. `None` when no token program is written.
pub(crate) fn written_token_program_index(
    field: &ParsedField,
    all_fields: &[ParsedField],
) -> Option<Result<usize, TokenStream>> {
    written_token_program(field)?;
    Some(resolve_filled(&TOKEN_PROGRAM, field, all_fields))
}

/// `written_token_program_index` for constraints read from a field that has
/// no `ParsedField`.
pub(crate) fn written_token_program_index_in(
    constraints: &[PluginConstraint],
    all_fields: &[ParsedField],
) -> Option<Result<usize, TokenStream>> {
    let written = written_token_program_in(constraints)?;
    Some(token_program_field_index(written, all_fields))
}

/// Whether a token program written in `constraints` runs `namespace`'s check.
pub(crate) fn token_program_triggers(
    constraints: &[PluginConstraint],
    namespace: &Namespace,
) -> bool {
    constraints.iter().any(|constraint| {
        constraint.key == TOKEN_PROGRAM_KEY
            && of(constraint)
                .is_some_and(|source| namespace.check.token_program_from.contains(&source.name))
    })
}

/// The index of the field a written token program names, or the compile error
/// when it names no field.
fn token_program_field_index(
    written: &syn::Expr,
    all_fields: &[ParsedField],
) -> Result<usize, TokenStream> {
    let named = match written {
        syn::Expr::Path(expr_path) => expr_path
            .path
            .get_ident()
            .and_then(|ident| all_fields.iter().position(|f| &f.ident == ident)),
        _ => None,
    };
    named.ok_or_else(|| {
        syn::Error::new_spanned(written, TOKEN_PROGRAM_NOT_A_FIELD).to_compile_error()
    })
}

fn written_token_program_in(constraints: &[PluginConstraint]) -> Option<&syn::Expr> {
    constraints
        .iter()
        .find(|constraint| of(constraint).is_some() && constraint.key == TOKEN_PROGRAM_KEY)
        .map(|constraint| &constraint.value)
}

/// The constraint `key` is, written at `path` in `namespace` or in one of its extensions.
/// `recorded` are the constraints already on the field.
pub(crate) fn constraint(
    namespace: &Namespace,
    path: syn::Path,
    key: Key,
    recorded: &[PluginConstraint],
) -> syn::Result<PluginConstraint> {
    let words: Vec<&Ident> = path.segments.iter().map(|word| &word.ident).collect();
    let extension = |name: &Ident, is_group: bool| {
        let mut extensions = namespace.extensions.iter();
        extensions.find(|ext| ext.is_group() == is_group && name == ext.name)
    };
    let extension = match words.as_slice() {
        [_, group, rest @ ..] => {
            let Some(extension) = extension(group, true) else {
                return Err(no_keys(group, words[0]));
            };
            if let Some(nested) = rest.first() {
                return Err(no_keys(nested, group));
            }
            if !extension.keys.iter().any(|valid| key.name == valid.name) {
                let valid = extension.key_names();
                return Err(not_a_key(&key.name, extension.name, &valid, ""));
            }
            Some(extension)
        }
        _ => extension(&key.name, false),
    };
    if extension.is_none() {
        validate_key(namespace, &key.name, recorded)?;
    }
    let is_flag = extension.is_some_and(|ext| ext.keys.iter().any(|key| key.value == Value::Flag));
    let name = key.name.clone();
    let (value, error) = if is_flag {
        (syn::parse_quote!(true), key.flag_and_error()?)
    } else {
        key.expr_and_error()?
    };
    if let (Some(error), None) = (&error, extension) {
        if !namespace.check.errors.iter().any(|(key, _)| name == key) {
            return Err(no_own_error(&name, &path, error));
        }
    }
    Ok(PluginConstraint {
        namespace: path,
        key: name,
        value,
        error,
    })
}

/// The errors written after `@` on the keys of its own that `namespace` checks, each with the name
/// of the `NaclacError` it replaces.
pub(crate) fn own_errors<'a>(
    constraints: &'a [PluginConstraint],
    namespace: &Namespace,
) -> Vec<(Ident, &'a syn::Expr)> {
    let mut own = Vec::new();
    for (key, replaced) in namespace.check.errors {
        let is_program = *key == TOKEN_PROGRAM_KEY;
        let written = constraints
            .iter()
            .filter(|constraint| constraint.key == key)
            .filter(|constraint| !extensions::is_extension_key(constraint))
            .find(|constraint| {
                of(constraint).is_some_and(|source| is_program || source.name == namespace.name)
            });
        if let Some(error) = written.and_then(|constraint| constraint.error.as_ref()) {
            own.push((format_ident!("{replaced}"), error));
        }
    }
    own
}

/// Rejects an `@ Error` on a key that a field doing `target` never checks.
pub(crate) fn validate_own_errors(
    constraints: &[PluginConstraint],
    target: Target,
) -> syn::Result<()> {
    if target == Target::Existing {
        return Ok(());
    }
    for constraint in constraints {
        let Some(error) = &constraint.error else {
            continue;
        };
        let (key, source) = (&constraint.key, &constraint.namespace.segments[0].ident);
        let is_checked = NAMESPACES.iter().any(|namespace| {
            let check = &namespace.check;
            let is_passed = key == TOKEN_PROGRAM_KEY
                && check.token_program_from.iter().any(|from| source == from);
            check.when == CheckWhen::UnlessCreated && (source == namespace.name || is_passed)
        });
        if target == Target::New || !is_checked {
            return Err(syn::Error::new_spanned(
                error,
                format!(
                    "Naclac Error: this field creates its account and never checks `{key}` \
                     itself, so the error after `@` is never returned. Remove it."
                ),
            ));
        }
    }
    Ok(())
}

/// Rejects a key `namespace` does not define, and a second token program
/// on the same field, before the constraint is recorded.
fn validate_key(
    namespace: &Namespace,
    key: &Ident,
    recorded: &[PluginConstraint],
) -> syn::Result<()> {
    if !namespace.keys.iter().any(|valid| key == valid) {
        let hint = match namespace.key_hint {
            Some((slip, hint)) if key == slip => hint,
            _ => namespace.extensions_hint,
        };
        return Err(not_a_key(key, namespace.name, namespace.keys, hint));
    }
    if key == TOKEN_PROGRAM_KEY && written_token_program_in(recorded).is_some() {
        return Err(syn::Error::new_spanned(key, TOKEN_PROGRAM_TWICE));
    }
    Ok(())
}

/// The keys of the builtin namespaces in `constraints` whose value is one name, with that name.
pub(crate) fn named_fields(constraints: &[PluginConstraint]) -> Vec<(String, &Ident)> {
    constraints
        .iter()
        .filter(|constraint| is_builtin(constraint))
        .filter_map(|constraint| match &constraint.value {
            syn::Expr::Path(path) => {
                let named = path.path.get_ident()?;
                Some((format!("`{}`", constraint.key), named))
            }
            _ => None,
        })
        .collect()
}

/// Whether `constraints` have the key that makes `create`'s `namespace` create the account.
fn creates(constraints: &[PluginConstraint], namespace: &Namespace, create: &Create) -> bool {
    has(&written_in(constraints, namespace), create.trigger)
}

/// The error for a created field that more than one namespace would create.
pub(crate) fn two_creators_error(constraints: &[PluginConstraint]) -> Option<String> {
    let mut creators = NAMESPACES.iter().filter(|namespace| {
        let create = namespace.create.as_ref();
        create.is_some_and(|create| creates(constraints, namespace, create))
    });
    let (first, second) = (creators.next()?, creators.next()?);
    Some(format!(
        "Naclac Error: `{}` and `{}` each create a different account, and this field is only one. \
         Keep the one you want.",
        first.name, second.name
    ))
}

/// The error for a created field with keys of a namespace that does not create it, because its
/// creating key is missing. A token program alone may belong to the namespace that does.
pub(crate) fn creating_key_error(constraints: &[PluginConstraint]) -> Option<String> {
    let is_created = NAMESPACES.iter().any(|namespace| {
        let create = namespace.create.as_ref();
        create.is_some_and(|create| creates(constraints, namespace, create))
    });
    NAMESPACES.iter().find_map(|namespace| {
        let create = namespace.create.as_ref()?;
        let mut keys = constraints.iter().filter(|constraint| {
            let first = constraint.namespace.segments.first();
            first.is_some_and(|first| first.ident == namespace.name)
        });
        let is_used = keys.any(|key| !is_created || key.key != TOKEN_PROGRAM_KEY);
        if !is_used || creates(constraints, namespace, create) {
            return None;
        }
        Some(format!(
            "Naclac Error: `{}` on a field that creates its account needs `{}`, the key that makes \
             it create one.",
            namespace.name, create.trigger
        ))
    })
}

/// Rejects values of the namespaces' own keys that the account of a field doing `target` can't
/// have when it is new.
pub(crate) fn validate_created(
    constraints: &[PluginConstraint],
    target: Target,
) -> syn::Result<()> {
    if target == Target::Existing {
        return Ok(());
    }
    for constraint in constraints {
        let (key, value) = (&constraint.key, &constraint.value);
        let created_by = of(constraint).filter(|_| !extensions::is_extension_key(constraint));
        let Some(Namespace {
            name,
            create: Some(create),
            ..
        }) = created_by
        else {
            continue;
        };
        if is_none(value) && create.required.iter().any(|required| key == required.key) {
            return Err(syn::Error::new_spanned(
                value,
                format!(
                    "Naclac Error: `{key}` of `{name}` can't be `None` on a field that creates its \
                     account: a new one needs an address."
                ),
            ));
        }
        if !create.only_existing.iter().any(|only| key == only) {
            continue;
        }
        if target == Target::New {
            return Err(syn::Error::new_spanned(
                key,
                format!(
                    "Naclac Error: `{key}` of `{name}` checks an account that already exists, and \
                     this field creates a new one. Remove it."
                ),
            ));
        }
        if !is_none(value) {
            return Err(syn::Error::new_spanned(
                value,
                format!(
                    "Naclac Error: a new account has no `{key}`, so with `init_if_needed` the \
                     `{key}` of `{name}` can only be `None`."
                ),
            ));
        }
    }
    Ok(())
}

/// The error for `init_unchecked` on a field a namespace creates that does
/// not support it.
pub(crate) fn init_unchecked_error(constraints: &[PluginConstraint]) -> Option<&'static str> {
    NAMESPACES.iter().find_map(|namespace| {
        let create = namespace.create.as_ref()?;
        if creates(constraints, namespace, create) {
            create.rejects_init_unchecked
        } else {
            None
        }
    })
}

/// The namespace that creates `field`'s account, if any.
pub(crate) fn creator(field: &ParsedField) -> Option<(&'static Namespace, &'static Create)> {
    NAMESPACES.iter().find_map(|namespace| {
        let create = namespace.create.as_ref()?;
        has(&written(field, namespace), create.trigger).then_some((namespace, create))
    })
}

/// Resolves `filled` to a field index (written token program first, else the
/// sole matching marker field in `filled.from`).
pub(crate) fn resolve_filled(
    filled: &Filled,
    field: &ParsedField,
    all_fields: &[ParsedField],
) -> Result<usize, TokenStream> {
    if filled.key == TOKEN_PROGRAM_KEY {
        if let Some(written) = written_token_program(field) {
            return token_program_field_index(written, all_fields);
        }
    }
    let candidates: Vec<usize> = all_fields
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            crate::accounts::field::init_cpi::program_marker_ident(&f.ty)
                .is_some_and(|marker| filled.from.contains(&marker.as_str()))
        })
        .map(|(index, _)| index)
        .collect();
    match candidates.as_slice() {
        [only] => Ok(*only),
        [] => Err(syn::Error::new_spanned(&field.ident, filled.missing).to_compile_error()),
        several => {
            let names = several
                .iter()
                .map(|&index| format!("`{}`", all_fields[index].ident))
                .collect::<Vec<_>>()
                .join(", ");
            Err(
                syn::Error::new_spanned(&field.ident, filled.ambiguous.replace("{fields}", &names))
                    .to_compile_error(),
            )
        }
    }
}

/// Returns IDL PDA `(seeds, program)` if `field` triggers a namespace PDA.
#[cfg(feature = "idl-build")]
pub(crate) fn idl_pda(
    field: &ParsedField,
    all_fields: &[ParsedField],
) -> Result<Option<(Vec<syn::Expr>, syn::Expr)>, TokenStream> {
    for namespace in NAMESPACES {
        let Some(pda) = &namespace.idl_pda else {
            continue;
        };
        let written = written(field, namespace);
        if !pda.trigger.iter().any(|key| has(&written, key)) {
            continue;
        }
        let mut seeds = Vec::new();
        for seed in pda.seeds {
            match seed {
                IdlPdaSeed::Key(key) => {
                    let key = *key;
                    let Some((_, value)) =
                        written.iter().find(|(written_key, _)| *written_key == key)
                    else {
                        return Err(syn::Error::new_spanned(
                            &field.ident,
                            format!(
                                "Naclac Error: `{}` needs `{key}` to describe this account's \
                                 address in the IDL.",
                                namespace.name
                            ),
                        )
                        .to_compile_error());
                    };
                    seeds.push((*value).clone());
                }
                IdlPdaSeed::Filled(filled) => {
                    let ident = &all_fields[resolve_filled(filled, field, all_fields)?].ident;
                    seeds.push(syn::parse_quote!(#ident));
                }
            }
        }
        let program = syn::parse_str::<syn::Expr>(pda.program)
            .expect("a namespace's IDL program is a path expression");
        return Ok(Some((seeds, program)));
    }
    Ok(None)
}

/// The first of `required` not written, as a compile error at the field.
pub(crate) fn first_missing(
    required: &[Required],
    written: &[(&Ident, &syn::Expr)],
    field: &ParsedField,
) -> Option<TokenStream> {
    required
        .iter()
        .find(|required| !has(written, required.key))
        .map(|required| syn::Error::new_spanned(&field.ident, required.message).to_compile_error())
}

/// The first of `forbidden` written, as a compile error at its value.
pub(crate) fn first_forbidden(
    forbidden: &[Required],
    written: &[(&Ident, &syn::Expr)],
    field: &ParsedField,
) -> Option<TokenStream> {
    forbidden.iter().find_map(|forbidden| {
        let (_, value) = written.iter().find(|(key, _)| *key == forbidden.key)?;
        let message = forbidden
            .message
            .replace("{field}", &field.ident.to_string());
        Some(syn::Error::new_spanned(value, message).to_compile_error())
    })
}

/// Where errors in a field's generated constraint checks point when it has no
/// seeds: its `token::mint` value, if written.
pub(crate) fn check_span(field: &ParsedField) -> Option<proc_macro2::Span> {
    use syn::spanned::Spanned;
    let token = namespace("token")?;
    written(field, token)
        .into_iter()
        .find(|(key, _)| *key == "mint")
        .map(|(_, value)| value.span())
}

/// The namespace's path as tokens.
pub(crate) fn path_tokens(namespace: &Namespace) -> TokenStream {
    let path: syn::Path = syn::parse_str(namespace.path)
        .unwrap_or_else(|_| panic!("builtin namespace paths are valid Rust paths"));
    quote! { #path }
}

#[cfg(test)]
#[path = "../../../tests/unit/accounts/field/builtin_namespaces.rs"]
mod tests;
