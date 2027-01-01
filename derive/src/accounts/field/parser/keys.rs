//! The one reader of the keys in a field's `#[account(...)]`. A key of a namespace is written
//! `mint::decimals = 6` or `mint(decimals = 6)`, and both give the same `Key`, so nothing that
//! uses a `Key` can depend on the style it was written in.

use syn::{
    ext::IdentExt, parenthesized, parse::ParseStream, punctuated::Punctuated, token::Paren,
    Attribute, Error, Expr, Ident, Path, PathSegment, Token,
};

/// One key: `mut`, `payer = maker`, or `decimals = 6` in the namespace `mint`. The size of a
/// `realloc`, written `realloc = 8` or `realloc(space = 8)`, is `space` in the namespace `realloc`.
pub(crate) struct Key {
    pub(crate) namespace: Option<Path>,
    pub(crate) name: Ident,
    value: Option<Value>,
}

/// `= expr`, or `= expr @ error`.
struct Value {
    equals: Token![=],
    expr: Expr,
    error: Option<(Token![@], Expr)>,
}

const EXPECTED_COMMA: &str = "expected `,`";

impl Key {
    /// Whether this is the key `name` outside any namespace.
    pub(crate) fn is(&self, name: &str) -> bool {
        self.namespace.is_none() && self.name == name
    }

    pub(crate) fn has_value(&self) -> bool {
        self.value.is_some()
    }

    /// The key's value and the error after its `@`, those that are written.
    pub(crate) fn exprs(&self) -> impl Iterator<Item = &Expr> {
        self.value.iter().flat_map(|value| {
            let error = value.error.as_ref().map(|(_, error)| error);
            core::iter::once(&value.expr).chain(error)
        })
    }

    /// Checks that the key has no value.
    pub(crate) fn flag(self) -> syn::Result<()> {
        match self.value {
            Some(value) => Err(Error::new_spanned(value.equals, EXPECTED_COMMA)),
            None => Ok(()),
        }
    }

    /// The value of a key that takes no `@ Error`.
    pub(crate) fn expr(self) -> syn::Result<Expr> {
        let value = self.required_value()?;
        match value.error {
            Some((at, _)) => Err(Error::new_spanned(at, EXPECTED_COMMA)),
            None => Ok(value.expr),
        }
    }

    pub(crate) fn expr_and_error(self) -> syn::Result<(Expr, Option<Expr>)> {
        let value = self.required_value()?;
        Ok((value.expr, value.error.map(|(_, error)| error)))
    }

    /// The value of a key that names a field.
    pub(crate) fn field(self) -> syn::Result<Ident> {
        let expr = self.expr()?;
        let ident = match &expr {
            Expr::Path(path) => path.path.get_ident().cloned(),
            _ => None,
        };
        ident.ok_or_else(|| Error::new_spanned(expr, "expected identifier"))
    }

    /// The value of a key that takes a list.
    pub(crate) fn list(self) -> syn::Result<syn::ExprArray> {
        match self.expr()? {
            Expr::Array(list) => Ok(list),
            other => Err(Error::new_spanned(other, "expected square brackets")),
        }
    }

    fn required_value(self) -> syn::Result<Value> {
        let described = self.described();
        self.value.ok_or_else(|| {
            let message = format!("Naclac Error: {described} needs a value.");
            Error::new_spanned(&self.name, message)
        })
    }

    /// The key as an error names it, which is the same for both styles.
    fn described(&self) -> String {
        match &self.namespace {
            Some(namespace) => format!("`{}` of `{}`", self.name, path_text(namespace)),
            None => format!("`{}`", self.name),
        }
    }
}

/// The error for a key a namespace of the framework does not have, so a misspelled key can never
/// compile into a missing check.
pub(crate) fn not_a_key(name: &Ident, namespace: &str, valid: &[&str], hint: &str) -> Error {
    let list = valid
        .iter()
        .map(|key| format!("`{key}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Error::new_spanned(
        name,
        format!("Naclac Error: `{name}` is not a key of `{namespace}`. Valid keys: {list}.{hint}"),
    )
}

/// The error for a key under `nested`, which is itself a key of `parent` and has none.
pub(crate) fn no_keys(nested: &Ident, parent: impl core::fmt::Display) -> Error {
    Error::new_spanned(
        nested,
        format!("Naclac Error: `{nested}` of `{parent}` takes no keys of its own."),
    )
}

fn path_text(path: &Path) -> String {
    let words: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
    words.join("::")
}

/// The keys of every `#[account(...)]` in `attrs`, in written order. A key written twice, in
/// either style, is rejected.
pub(crate) fn read_keys(attrs: &[Attribute]) -> syn::Result<Vec<Key>> {
    let mut keys = Vec::new();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("account")) {
        attr.parse_args_with(|input: ParseStream| read_list(input, None, &mut keys))?;
    }
    Ok(keys)
}

/// Reads the comma-separated keys of the attribute, or of one namespace's parentheses.
fn read_list(input: ParseStream, namespace: Option<&Path>, keys: &mut Vec<Key>) -> syn::Result<()> {
    while !input.is_empty() {
        let path = read_path(input, namespace)?;
        if path.segments[0].ident == "unsafe" {
            add(keys, read_unsafe_alias(input, &path)?)?;
        } else if input.peek(Paren) {
            let content;
            parenthesized!(content in input);
            if content.is_empty() {
                let last = path.segments.last().map(|segment| &segment.ident);
                return Err(Error::new_spanned(
                    last,
                    format!(
                        "Naclac Error: `{}` has no keys in its parentheses. Write them inside, or \
                         remove it.",
                        path_text(&path)
                    ),
                ));
            }
            read_list(&content, Some(&path), keys)?;
        } else {
            let value = read_value(input)?;
            add(keys, key_at(path, value)?)?;
        }
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    Ok(())
}

/// Reads `word` or `word::word`, and puts it under `namespace`.
fn read_path(input: ParseStream, namespace: Option<&Path>) -> syn::Result<Path> {
    let mut path = match namespace {
        Some(namespace) => namespace.clone(),
        None => Path {
            leading_colon: input.parse()?,
            segments: Punctuated::new(),
        },
    };
    loop {
        let word = Ident::parse_any(input)?;
        path.segments.push(PathSegment::from(word));
        if !input.peek(Token![::]) {
            return Ok(path);
        }
        input.parse::<Token![::]>()?;
    }
}

fn read_value(input: ParseStream) -> syn::Result<Option<Value>> {
    if input.is_empty() || input.peek(Token![,]) {
        return Ok(None);
    }
    let equals = input.parse()?;
    let expr = input.parse()?;
    let error = if input.peek(Token![@]) {
        Some((input.parse()?, input.parse()?))
    } else {
        None
    };
    Ok(Some(Value {
        equals,
        expr,
        error,
    }))
}

/// Reads the parentheses of `unsafe(alias)`, which is one key and not a namespace.
fn read_unsafe_alias(input: ParseStream, path: &Path) -> syn::Result<Key> {
    let name = path.segments[0].ident.clone();
    let rejected = Error::new_spanned(
        &name,
        "Naclac Error: `unsafe(..)` takes only `alias`; write `unsafe(alias)`.",
    );
    if path.segments.len() != 1 || !input.peek(Paren) {
        return Err(rejected);
    }
    let content;
    parenthesized!(content in input);
    match content.parse::<Ident>() {
        Ok(alias) if alias == "alias" && content.is_empty() => Ok(Key {
            namespace: None,
            name,
            value: None,
        }),
        _ => Err(rejected),
    }
}

/// The key whose name is the last word of `path`.
fn key_at(mut path: Path, value: Option<Value>) -> syn::Result<Key> {
    let not_a_name = Error::new_spanned(
        &path,
        "Naclac Error: expected a field name for this relation constraint.",
    );
    let Some(PathSegment { ident: name, .. }) = path.segments.pop() else {
        return Err(not_a_name);
    };
    path.segments.pop_punct();
    if !path.segments.is_empty() {
        return Ok(Key {
            namespace: Some(path),
            name,
            value,
        });
    }
    if path.leading_colon.is_some() {
        return Err(not_a_name);
    }
    if name == "realloc" {
        return Ok(Key {
            name: Ident::new("space", name.span()),
            namespace: Some(Path::from(name)),
            value,
        });
    }
    Ok(Key {
        namespace: None,
        name,
        value,
    })
}

fn add(keys: &mut Vec<Key>, key: Key) -> syn::Result<()> {
    let repeated = keys
        .iter()
        .any(|other| other.name == key.name && other.namespace == key.namespace);
    if repeated {
        return Err(Error::new_spanned(
            &key.name,
            format!(
                "Naclac Error: {} is written more than once on this field; keep one.",
                key.described()
            ),
        ));
    }
    keys.push(key);
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/accounts/field/parser/keys.rs"]
mod tests;
