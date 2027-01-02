//! The Token-2022 extension keys of the builtin namespaces: which there are, which of them go
//! together, and the checks they make on an existing account. `creation` writes those of a new
//! one.

use {
    super::{namespace, Namespace, NAMESPACES},
    crate::accounts::field::parser::PluginConstraint,
    proc_macro2::{Ident, TokenStream},
    quote::{format_ident, quote},
    syn::{Error, Expr},
};

pub(crate) struct Extension {
    pub name: &'static str,
    /// The keys written in its parentheses. An extension that is a key itself has one, with its
    /// own name.
    pub keys: &'static [ExtensionKey],
    pub created: Created,
}

/// How a new account gets an extension.
pub(crate) enum Created {
    /// By a batch step before the account is initialized.
    Before {
        step: &'static str,
        /// The type of its entry in the account's data.
        entry: &'static str,
    },
    /// By a step of its own once the mint is initialized, signed by the mint authority. The mint
    /// must have the extension `pointer`, which points to itself unless written.
    After {
        pointer: &'static str,
        /// The type of its entry, unless the length of the entry varies.
        entry: Option<&'static str>,
    },
    /// Not at all: the key only checks an existing account.
    Never,
}

pub(crate) struct ExtensionKey {
    pub name: &'static str,
    pub value: Value,
    /// The field of the batch step it fills.
    pub step_field: &'static str,
    /// Whether an existing account can be checked against it.
    pub on_existing: bool,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    /// Written without a value.
    Flag,
    /// An address, or `None` for nobody.
    OptAddress,
    /// An address Token-2022 requires on a new mint. An existing mint is also checked for `None`.
    Address,
    /// A field of the struct, whose account the instruction takes.
    Account,
    /// A field of the struct, or `None` for nobody.
    OptAccount,
    Number(&'static str),
    Text,
    AccountState,
    ExtensionTypes,
}

const fn key(name: &'static str, value: Value, step_field: &'static str) -> ExtensionKey {
    ExtensionKey {
        name,
        value,
        step_field,
        on_existing: true,
    }
}

/// A key whose value an existing account can't be checked against.
const fn new_only(name: &'static str, value: Value, step_field: &'static str) -> ExtensionKey {
    ExtensionKey {
        name,
        value,
        step_field,
        on_existing: false,
    }
}

const fn before(step: &'static str, entry: &'static str) -> Created {
    Created::Before { step, entry }
}

const INTEREST_BEARING: &str = "interest_bearing";
const SCALED_UI_AMOUNT: &str = "scaled_ui_amount";
pub(super) const METADATA: &str = "metadata";
pub(super) const GROUP: &str = "group";
pub(super) const GROUP_MEMBER: &str = "group_member";

pub(super) const MINT_EXTENSIONS: &[Extension] = &[
    Extension {
        name: "transfer_fee",
        keys: &[
            new_only(
                "basis_points",
                Value::Number("u16"),
                "transfer_fee_basis_points",
            ),
            new_only("maximum_fee", Value::Number("u64"), "maximum_fee"),
            key(
                "config_authority",
                Value::OptAddress,
                "transfer_fee_config_authority",
            ),
            key(
                "withdraw_withheld_authority",
                Value::OptAddress,
                "withdraw_withheld_authority",
            ),
        ],
        created: before("InitializeTransferFeeConfigStep", "TransferFeeConfig"),
    },
    Extension {
        name: "close_authority",
        keys: &[key("close_authority", Value::OptAddress, "close_authority")],
        created: before("InitializeMintCloseAuthorityStep", "MintCloseAuthority"),
    },
    Extension {
        name: "default_account_state",
        keys: &[key("default_account_state", Value::AccountState, "state")],
        created: before("InitializeDefaultAccountStateStep", "DefaultAccountState"),
    },
    Extension {
        name: "non_transferable",
        keys: &[key("non_transferable", Value::Flag, "")],
        created: before("InitializeNonTransferableMintStep", "NonTransferable"),
    },
    Extension {
        name: INTEREST_BEARING,
        keys: &[
            new_only("rate", Value::Number("i16"), "rate"),
            key("rate_authority", Value::OptAddress, "rate_authority"),
        ],
        created: before("InitializeInterestBearingMintStep", "InterestBearingConfig"),
    },
    Extension {
        name: "permanent_delegate",
        keys: &[key("permanent_delegate", Value::Address, "delegate")],
        created: before("InitializePermanentDelegateStep", "PermanentDelegate"),
    },
    Extension {
        name: "transfer_hook",
        keys: &[
            key("program_id", Value::OptAddress, "hook_program_id"),
            key("authority", Value::OptAddress, "authority"),
        ],
        created: before("InitializeTransferHookStep", "TransferHook"),
    },
    Extension {
        name: "metadata_pointer",
        keys: &[
            key("metadata_address", Value::OptAddress, "metadata_address"),
            key("authority", Value::OptAddress, "authority"),
        ],
        created: before("InitializeMetadataPointerStep", "MetadataPointer"),
    },
    Extension {
        name: "group_pointer",
        keys: &[
            key("group_address", Value::OptAddress, "group_address"),
            key("authority", Value::OptAddress, "authority"),
        ],
        created: before("InitializeGroupPointerStep", "GroupPointer"),
    },
    Extension {
        name: "group_member_pointer",
        keys: &[
            key("member_address", Value::OptAddress, "member_address"),
            key("authority", Value::OptAddress, "authority"),
        ],
        created: before("InitializeGroupMemberPointerStep", "GroupMemberPointer"),
    },
    Extension {
        name: SCALED_UI_AMOUNT,
        keys: &[
            new_only("multiplier", Value::Number("f64"), "multiplier"),
            key("authority", Value::OptAddress, "authority"),
        ],
        created: before("InitializeScaledUiAmountConfigStep", "ScaledUiAmountConfig"),
    },
    Extension {
        name: "pausable",
        keys: &[key("pausable", Value::Address, "authority")],
        created: before("InitializePausableConfigStep", "PausableConfig"),
    },
    Extension {
        name: "permissioned_burn",
        keys: &[key("permissioned_burn", Value::Address, "authority")],
        created: before("InitializePermissionedBurnStep", "PermissionedBurnConfig"),
    },
    Extension {
        name: METADATA,
        keys: &[
            new_only("name", Value::Text, "name"),
            new_only("symbol", Value::Text, "symbol"),
            new_only("uri", Value::Text, "uri"),
            key("update_authority", Value::OptAccount, "update_authority"),
        ],
        created: Created::After {
            pointer: "metadata_pointer",
            entry: None,
        },
    },
    Extension {
        name: GROUP,
        keys: &[
            new_only("max_size", Value::Number("u64"), "max_size"),
            key("update_authority", Value::OptAddress, "update_authority"),
        ],
        created: Created::After {
            pointer: "group_pointer",
            entry: Some("TokenGroup"),
        },
    },
    Extension {
        name: GROUP_MEMBER,
        keys: &[
            new_only("group", Value::Account, "group"),
            new_only(
                "group_update_authority",
                Value::Account,
                "group_update_authority",
            ),
        ],
        created: Created::After {
            pointer: "group_member_pointer",
            entry: Some("TokenGroupMember"),
        },
    },
    Extension {
        name: "allowed_extensions",
        keys: &[key("allowed_extensions", Value::ExtensionTypes, "")],
        created: Created::Never,
    },
];

pub(super) const TOKEN_EXTENSIONS: &[Extension] = &[Extension {
    name: "immutable_owner",
    keys: &[key("immutable_owner", Value::Flag, "")],
    created: before("InitializeImmutableOwnerStep", "ImmutableOwner"),
}];

impl Extension {
    /// Whether its keys are written in parentheses of its own.
    pub(crate) fn is_group(&self) -> bool {
        !matches!(self.keys, [only] if only.name == self.name)
    }

    pub(crate) fn key_names(&self) -> Vec<&'static str> {
        self.keys.iter().map(|key| key.name).collect()
    }
}

/// An extension key written on a field.
pub(crate) struct WrittenKey<'a> {
    pub extension: &'static Extension,
    pub key: &'static ExtensionKey,
    pub ident: &'a Ident,
    pub value: &'a Expr,
    /// The `Error` of `key = .. @ Error`.
    pub error: Option<&'a Expr>,
}

impl WrittenKey<'_> {
    /// What the key is called after both its words: the name of its check, and of its local.
    pub(super) fn full_name(&self) -> String {
        if self.extension.is_group() {
            format!("{}_{}", self.extension.name, self.key.name)
        } else {
            self.key.name.to_string()
        }
    }

    pub(super) fn local(&self) -> Ident {
        format_ident!("__ext_{}", self.full_name())
    }

    pub(super) fn is_none(&self) -> bool {
        is_none(self.value)
    }

    /// Returns the error of `call`, the key's check, from the closure it runs in. When the account
    /// does not match a key that has an error of its own, that one is left in `__own_error`.
    fn check(&self, call: TokenStream) -> TokenStream {
        let Some(own) = self.error else {
            return quote! { #call?; };
        };
        quote! {
            if let ::core::result::Result::Err(__error) = #call {
                if __error == naclac_lang::prelude::NaclacError::ConstraintTokenExtension {
                    __own_error = ::core::option::Option::Some(#own.into());
                }
                return ::core::result::Result::Err(__error);
            }
        }
    }

    /// `let <local>: <ty> = <value>;`
    pub(super) fn binding(&self, ty: TokenStream, source: TokenStream) -> TokenStream {
        let local = self.local();
        let source = typed_none_or(self.value, source);
        quote! {
            let #local: #ty = naclac_lang::prelude::ConstraintValue::into_value(#source);
        }
    }
}

pub(super) fn is_none(value: &Expr) -> bool {
    matches!(value, Expr::Path(path) if path.path.is_ident("None"))
}

/// `source`, the reference to `value`, or a typed `None` when that is what is written: generated
/// code that converts it to its key's type does not say of what type it is.
pub(crate) fn typed_none_or(value: &Expr, source: TokenStream) -> TokenStream {
    if is_none(value) {
        quote! { &::core::option::Option::<naclac_lang::prelude::Address>::None }
    } else {
        source
    }
}

/// The extension key a constraint is, if it is one.
fn extension_key(
    constraint: &PluginConstraint,
) -> Option<(
    &'static Namespace,
    &'static Extension,
    &'static ExtensionKey,
)> {
    let mut words = constraint.namespace.segments.iter().map(|word| &word.ident);
    let namespace = namespace(&words.next()?.to_string())?;
    let group = words.next();
    if words.next().is_some() {
        return None;
    }
    let mut extensions = namespace.extensions.iter();
    let extension = match group {
        Some(name) => extensions.find(|ext| ext.is_group() && name == ext.name),
        None => extensions.find(|ext| !ext.is_group() && constraint.key == ext.name),
    }?;
    let mut keys = extension.keys.iter();
    let key = keys.find(|key| constraint.key == key.name)?;
    Some((namespace, extension, key))
}

pub(super) fn is_extension_key(constraint: &PluginConstraint) -> bool {
    extension_key(constraint).is_some()
}

/// The extension keys of `namespace` in `constraints`, in written order.
pub(crate) fn written_extensions<'a>(
    constraints: &'a [PluginConstraint],
    namespace: &Namespace,
) -> Vec<WrittenKey<'a>> {
    constraints
        .iter()
        .filter_map(|constraint| {
            let (of, extension, key) = extension_key(constraint)?;
            (of.name == namespace.name).then_some(WrittenKey {
                extension,
                key,
                ident: &constraint.key,
                value: &constraint.value,
                error: constraint.error.as_ref(),
            })
        })
        .collect()
}

/// What a field does with the account its extension keys are about.
#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// `init`: always creates it.
    New,
    /// `init_if_needed`: creates it, or checks an existing one.
    NewOrExisting,
    Existing,
}

fn needs_init(name: &str, extension: &Extension, at: &Ident) -> Error {
    Error::new_spanned(
        at,
        format!(
            "Naclac Error: `{name}` of `{}` can't be checked on an existing mint, so it is only \
             for a field with `init`.",
            extension.name
        ),
    )
}

/// Rejects extension keys that can't be together, or not on a field that does `target`.
pub(crate) fn validate(constraints: &[PluginConstraint], target: Target) -> syn::Result<()> {
    for namespace in NAMESPACES {
        let written = written_extensions(constraints, namespace);
        for key in &written {
            validate_key(key, target)?;
        }
        reject_both_amount_displays(&written)?;
        if target != Target::Existing {
            validate_creation(namespace, &written, target)?;
        }
    }
    Ok(())
}

fn validate_key(written: &WrittenKey, target: Target) -> syn::Result<()> {
    let name = written.key.name;
    if target != Target::New && !written.key.on_existing {
        return Err(needs_init(name, written.extension, written.ident));
    }
    if target == Target::New && matches!(written.extension.created, Created::Never) {
        return Err(Error::new_spanned(
            written.ident,
            format!(
                "Naclac Error: `{name}` checks a mint that already exists, and `init` creates a \
                 new one. Remove it."
            ),
        ));
    }
    if target != Target::Existing && written.key.value == Value::Address && written.is_none() {
        return Err(Error::new_spanned(
            written.value,
            format!(
                "Naclac Error: Token-2022 needs an address for `{name}` of a new mint. For a mint \
                 without it, remove the key."
            ),
        ));
    }
    Ok(())
}

fn reject_both_amount_displays(written: &[WrittenKey]) -> syn::Result<()> {
    let first = |name: &str| written.iter().find(|key| key.extension.name == name);
    match (first(INTEREST_BEARING), first(SCALED_UI_AMOUNT)) {
        (Some(_), Some(second)) => Err(Error::new_spanned(
            second.ident,
            "Naclac Error: a mint can't have both `interest_bearing` and `scaled_ui_amount`. \
             Remove one of them.",
        )),
        _ => Ok(()),
    }
}

/// Requires every key of each extension a new account gets.
fn validate_creation(
    namespace: &Namespace,
    written: &[WrittenKey],
    target: Target,
) -> syn::Result<()> {
    for extension in namespace.extensions {
        let keys: Vec<_> = written
            .iter()
            .filter(|key| key.extension.name == extension.name)
            .collect();
        let Some(at) = keys.first() else {
            continue;
        };
        let missing = extension
            .keys
            .iter()
            .find(|key| !keys.iter().any(|written| written.key.name == key.name));
        let Some(missing) = missing else {
            continue;
        };
        if target == Target::NewOrExisting && !missing.on_existing {
            return Err(needs_init(missing.name, extension, at.ident));
        }
        let hint = match missing.value {
            Value::OptAddress | Value::OptAccount => " Write `None` for nobody.",
            _ => "",
        };
        return Err(Error::new_spanned(
            at.ident,
            format!(
                "Naclac Error: `{}` of a new mint needs `{}`.{hint}",
                extension.name, missing.name
            ),
        ));
    }
    Ok(())
}

/// The path of the functions the generated code calls for extensions.
pub(super) fn path() -> TokenStream {
    quote! { naclac_lang::token_constraints::extensions }
}

/// The checks of `written` on `account`, which the namespace's own check has accepted.
/// `reference` gives a reference to a written value.
pub(crate) fn check_tokens(
    namespace: &Namespace,
    written: &[WrittenKey],
    account: TokenStream,
    index: TokenStream,
    reference: impl Fn(&Expr) -> TokenStream,
) -> TokenStream {
    if written.is_empty() {
        return quote! {};
    }
    let mut bindings = Vec::new();
    let mut calls = Vec::new();
    let mut map_error = quote! { |e| e.err(#index) };
    if written.iter().any(|key| key.error.is_some()) {
        bindings.push(quote! {
            let mut __own_error = ::core::option::Option::<naclac_lang::prelude::ProgramError>::None;
        });
        map_error = quote! { |e| __own_error.unwrap_or_else(|| e.err(#index)) };
    }
    for key in written {
        let method = format_ident!("{}", key.full_name());
        let ty = match key.key.value {
            Value::Flag => {
                calls.push(key.check(quote! { __extensions.#method() }));
                continue;
            }
            Value::AccountState => quote! { naclac_lang::prelude::AccountState },
            Value::ExtensionTypes => quote! { &[u16] },
            _ => quote! { ::core::option::Option<naclac_lang::prelude::Address> },
        };
        bindings.push(key.binding(ty, reference(key.value)));
        let local = key.local();
        calls.push(key.check(quote! { __extensions.#method(#local) }));
    }
    let path = path();
    let check = format_ident!("check_{}", namespace.name);
    quote! {
        #(#bindings)*
        #path::#check(#account, |__extensions| {
            #(#calls)*
            ::core::result::Result::Ok(())
        })
        .map_err(#map_error)?;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/builtin_namespaces/extensions.rs"]
mod tests;
