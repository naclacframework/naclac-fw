//! Sorts the keys of one field into `RawAttrs`, before any combination is
//! validated.

use {
    super::{
        keys::{no_keys, no_own_error, not_a_key, read_keys, Key},
        PdaBump, PdaSeeds, PluginConstraint, RelationConfig,
    },
    crate::accounts::field::builtin_namespaces,
    syn::{Ident, Path},
};

fn parse_pda_seeds(expr: syn::Expr) -> syn::Result<PdaSeeds> {
    match expr {
        syn::Expr::Array(array) => Ok(PdaSeeds::List(array)),
        syn::Expr::Call(call) if is_seeds_function(&call.func) => Ok(PdaSeeds::Typed(call)),
        other => Err(syn::Error::new_spanned(
            other,
            "Naclac Error: `seeds` takes a list like `seeds = [SEED, owner.address().as_ref()]` \
             or a call like `seeds = Vault::seeds(owner)` of an `#[account]` with `#[seeds(..)]`.",
        )),
    }
}

fn is_seeds_function(func: &syn::Expr) -> bool {
    let syn::Expr::Path(path) = func else {
        return false;
    };
    path.path.segments.len() >= 2
        && path
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "seeds")
}

const RESERVED_KEYS: [&str; 19] = [
    "signer",
    "mut",
    "init",
    "init_if_needed",
    "init_unchecked",
    "owner",
    "address",
    "seeds",
    "bump",
    "executable",
    "unsafe",
    "alias",
    "dup",
    "payer",
    "space",
    "close",
    "rent_exempt",
    "realloc",
    "extra_accounts",
];

/// True for the derive's own keys, which are never relations.
pub(crate) fn is_reserved_key(name: &Ident) -> bool {
    RESERVED_KEYS.iter().any(|key| name == key)
}

/// The relation `name = target` or `name = target @ Error`.
pub(crate) fn relation(key: Key) -> syn::Result<RelationConfig> {
    if key.name == "has_one" {
        return Err(syn::Error::new_spanned(
            &key.name,
            "Naclac Error: `has_one` is not supported; name the field instead, e.g. \
             `#[account(maker = maker)]`.",
        ));
    }
    let field = key.name.clone();
    let (target, custom_error) = key.expr_and_error()?;
    Ok(RelationConfig {
        field,
        target,
        custom_error,
    })
}

/// The types of `any_of`, a list of bare type paths.
fn type_list(list: syn::ExprArray) -> syn::Result<Vec<syn::Type>> {
    let mut types = Vec::with_capacity(list.elems.len());
    for elem in list.elems {
        match elem {
            syn::Expr::Path(path) => types.push(syn::parse2(quote::quote! { #path })?),
            other => {
                return Err(syn::Error::new_spanned(
                    other,
                    "Naclac Error: `any_of` of `realloc` takes a list of bare type paths, e.g. \
                     `[Global]`.",
                ));
            }
        }
    }
    Ok(types)
}

#[derive(Default)]
pub(super) struct RawAttrs {
    pub(super) is_signer: bool,
    pub(super) is_mut: bool,
    pub(super) is_alias: bool,
    pub(super) is_dup: bool,
    pub(super) is_executable: bool,
    pub(super) is_rent_exempt: bool,
    pub(super) pda_program: Option<syn::Expr>,
    pub(super) pda_seed: Option<PdaSeeds>,
    pub(super) pda_bump: Option<PdaBump>,
    pub(super) is_init: bool,
    pub(super) is_init_if_needed: bool,
    pub(super) is_init_unchecked: bool,
    pub(super) close_destination: Option<Ident>,
    pub(super) init_payer: Option<syn::Expr>,
    pub(super) init_space: Option<syn::Expr>,
    pub(super) realloc_space: Option<syn::Expr>,
    pub(super) realloc_any_of: Option<Vec<syn::Type>>,
    /// The written `grow_only` of `realloc`.
    pub(super) realloc_grow_only: Option<Ident>,
    pub(super) realloc_payer: Option<Ident>,
    pub(super) relations: Vec<RelationConfig>,
    pub(super) owner: Option<syn::Expr>,
    pub(super) owner_error: Option<syn::Expr>,
    pub(super) address: Option<syn::Expr>,
    pub(super) address_error: Option<syn::Expr>,
    pub(super) extra_accounts: Option<syn::ExprArray>,
    pub(super) plugin_constraints: Vec<PluginConstraint>,
}

impl RawAttrs {
    pub(super) fn parse(field_attrs: &[syn::Attribute]) -> syn::Result<RawAttrs> {
        let mut raw = RawAttrs::default();
        for key in read_keys(field_attrs)? {
            match key.namespace.clone() {
                Some(namespace) => raw.add_namespaced(namespace, key)?,
                None => raw.add(key)?,
            }
        }
        Ok(raw)
    }

    fn add(&mut self, key: Key) -> syn::Result<()> {
        match key.name.to_string().as_str() {
            "signer" => self.is_signer = flag(key)?,
            "mut" => self.is_mut = flag(key)?,
            "dup" => self.is_dup = flag(key)?,
            "executable" => self.is_executable = flag(key)?,
            "rent_exempt" => self.is_rent_exempt = flag(key)?,
            "unsafe" => self.is_alias = flag(key)?,
            "alias" => {
                return Err(syn::Error::new_spanned(
                    &key.name,
                    "Naclac Error: bare `alias` is rejected; write `unsafe(alias)` to opt out of \
                     duplicate-mutable-account protection.",
                ));
            }
            "init" => {
                self.is_init = flag(key)?;
                self.is_mut = true;
            }
            "init_if_needed" => {
                self.is_init_if_needed = flag(key)?;
                self.is_mut = true;
            }
            "init_unchecked" => {
                self.is_init_unchecked = flag(key)?;
                self.is_mut = true;
            }
            "owner" => {
                let (owner, error) = key.expr_and_error()?;
                self.owner = Some(owner);
                self.owner_error = error;
            }
            "address" => {
                let (address, error) = key.expr_and_error()?;
                self.address = Some(address);
                self.address_error = error;
            }
            "seeds" => self.pda_seed = Some(parse_pda_seeds(key.expr()?)?),
            "bump" if key.has_value() => self.pda_bump = Some(PdaBump::Explicit(key.expr()?)),
            "bump" => self.pda_bump = Some(PdaBump::Auto),
            "extra_accounts" => self.extra_accounts = Some(key.list()?),
            "payer" => self.init_payer = Some(key.expr()?),
            "space" => self.init_space = Some(key.expr()?),
            "close" => self.close_destination = Some(key.field()?),
            _ => self.relations.push(relation(key)?),
        }
        Ok(())
    }

    /// A namespace the framework does not define is a plugin's, resolved in the program's scope.
    fn add_namespaced(&mut self, namespace: Path, key: Key) -> syn::Result<()> {
        let first = namespace.segments[0].ident.to_string();
        if let Some(builtin) = builtin_namespaces::namespace(&first) {
            let recorded = &self.plugin_constraints;
            let constraint = builtin_namespaces::constraint(builtin, namespace, key, recorded)?;
            self.plugin_constraints.push(constraint);
            return Ok(());
        }
        let is_own = first == "realloc" || first == "seeds";
        if let (true, Some(nested)) = (is_own, namespace.segments.iter().nth(1)) {
            return Err(no_keys(&nested.ident, first));
        }
        match first.as_str() {
            "realloc" => return self.add_realloc(key),
            "seeds" => {
                if key.name != "program" {
                    return Err(not_a_key(&key.name, "seeds", &["program"], ""));
                }
                self.pda_program = Some(key.expr()?);
                return Ok(());
            }
            _ => {}
        }
        let name = key.name.clone();
        let (value, error) = key.expr_and_error()?;
        if let Some(error) = error {
            return Err(no_own_error(&name, &namespace, &error));
        }
        self.plugin_constraints.push(PluginConstraint {
            namespace,
            key: name,
            value,
            error: None,
        });
        Ok(())
    }

    fn add_realloc(&mut self, key: Key) -> syn::Result<()> {
        match key.name.to_string().as_str() {
            "space" => self.realloc_space = Some(key.expr()?),
            "payer" => self.realloc_payer = Some(key.field()?),
            "any_of" => self.realloc_any_of = Some(type_list(key.list()?)?),
            "grow_only" => {
                self.realloc_grow_only = Some(key.name.clone());
                key.flag()?;
            }
            _ => {
                let valid = ["space", "payer", "grow_only", "any_of"];
                return Err(not_a_key(&key.name, "realloc", &valid, ""));
            }
        }
        Ok(())
    }
}

/// `true` for a written key that takes no value.
fn flag(key: Key) -> syn::Result<bool> {
    key.flag()?;
    Ok(true)
}
