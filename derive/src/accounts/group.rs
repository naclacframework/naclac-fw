//! Account groups: a `#[account(group)]` field of an Accounts struct, whose type
//! is another Accounts struct of the same crate. The group's accounts are
//! declared in place of the field, so every generator handles one flat list,
//! while the struct itself keeps the group nested.
//!
//! A derive sees only its own struct, so every `#[derive(Accounts)]` emits a
//! `macro_rules!` holding its struct (`helper_macro`). A struct with groups
//! expands to a call of its first group's macro (`next_call`), which passes both
//! structs to `__accounts_with_groups!`; that repeats until every group is
//! known, then expands the struct.

use {
    super::{ix_args::InstructionArgs, remaining},
    crate::accounts::field::parser::FieldGroup,
    proc_macro2::{Delimiter, Group, Ident, Span, TokenStream, TokenTree},
    quote::{format_ident, quote, ToTokens},
    syn::{
        ext::IdentExt,
        parse::{Parse, ParseStream},
        spanned::Spanned,
        Attribute, Data, DeriveInput, Field, Fields, FieldsNamed, Meta, Path, PathArguments, Type,
    },
};

/// The input of `__accounts_with_groups!`: the struct being expanded and the
/// structs of its groups so far, in declared order.
pub(super) struct Collected {
    pub(super) outer: TokenStream,
    pub(super) groups: Vec<TokenStream>,
}

/// Reads `{ newest group } { outer struct } { earlier group }*`.
impl Parse for Collected {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let newest = braced(input)?;
        let outer = braced(input)?;
        let mut groups = Vec::new();
        while !input.is_empty() {
            groups.push(braced(input)?);
        }
        groups.push(newest);
        Ok(Collected { outer, groups })
    }
}

fn braced(input: ParseStream) -> syn::Result<TokenStream> {
    let content;
    syn::braced!(content in input);
    content.parse()
}

/// The macro that lets another Accounts struct take this one as a group. It is
/// exported under the struct's own name, so importing the type imports it too.
/// Its names carry the call-site span, which keeps rustc from reporting an
/// Accounts struct that no other struct uses as a group.
pub(super) fn helper_macro(ast: &DeriveInput) -> TokenStream {
    let call_site = Span::call_site();
    let macro_name = format_ident!("__naclac_group_{}", ast.ident.unraw(), span = call_site);
    let mut exported = ast.ident.clone();
    exported.set_span(call_site);
    quote! {
        macro_rules! #macro_name {
            ($($input:tt)*) => {
                naclac_lang::prelude::__accounts_with_groups! { { #ast } $($input)* }
            };
        }
        pub(crate) use #macro_name as #exported;
    }
}

/// The macro call that fetches the first group not in `collected` yet, or
/// `None` when the struct has no other group.
pub(super) fn next_call(
    outer: &TokenStream,
    fields: &FieldsNamed,
    collected: &[TokenStream],
) -> syn::Result<Option<TokenStream>> {
    let next = group_fields(fields)?.into_iter().nth(collected.len());
    Ok(next.map(|group| {
        let path = group.path;
        quote! { #path! { { #outer } #({ #collected })* } }
    }))
}

/// Makes every token resolve at the macro's call site while keeping the
/// location errors point to. Tokens held by a `macro_rules!` otherwise have
/// their own scope, in which a group's checks could not see the generated
/// locals of the outer struct.
pub(super) fn resolve_at_call_site(tokens: TokenStream) -> TokenStream {
    tokens
        .into_iter()
        .map(|mut tree| {
            if let TokenTree::Group(group) = &tree {
                let inner = resolve_at_call_site(group.stream());
                tree = regroup(group, inner);
            }
            tree.set_span(tree.span().resolved_at(Span::call_site()));
            tree
        })
        .collect()
}

fn regroup(original: &Group, inner: TokenStream) -> TokenTree {
    let mut group = Group::new(original.delimiter(), inner);
    group.set_span(original.span());
    TokenTree::Group(group)
}

/// The `#[account(group)]` fields of a struct, in declared order.
fn group_fields(fields: &FieldsNamed) -> syn::Result<Vec<FieldGroup>> {
    let mut groups = Vec::new();
    for field in &fields.named {
        groups.extend(as_group(field)?);
    }
    Ok(groups)
}

/// The group a field stands for, or `None` for an account.
fn as_group(field: &Field) -> syn::Result<Option<FieldGroup>> {
    let mut keys = 0;
    let mut marked = false;
    for list in field.attrs.iter().filter_map(account_list) {
        for key in split_keys(list.clone()) {
            keys += 1;
            marked |= matches!(key.as_slice(), [TokenTree::Ident(ident)] if ident == "group");
        }
    }
    if !marked {
        return Ok(None);
    }
    if keys > 1 {
        return Err(syn::Error::new_spanned(
            &field.ident,
            "Naclac Error: `#[account(group)]` takes no other key. Write the checks on the \
             accounts inside the group.",
        ));
    }
    match (&field.ident, plain_path(&field.ty)) {
        (Some(ident), Some(path)) => Ok(Some(FieldGroup {
            ident: ident.clone(),
            path: path.clone(),
        })),
        _ => Err(syn::Error::new_spanned(
            &field.ty,
            "Naclac Error: a group's type is the plain name of another Accounts struct, without \
             `Option`, `Box` or generic parameters.",
        )),
    }
}

fn plain_path(ty: &Type) -> Option<&Path> {
    match ty {
        Type::Path(ty)
            if ty.qself.is_none()
                && ty
                    .path
                    .segments
                    .iter()
                    .all(|segment| matches!(segment.arguments, PathArguments::None)) =>
        {
            Some(&ty.path)
        }
        _ => None,
    }
}

/// The tokens inside an `#[account(...)]` attribute.
fn account_list(attr: &Attribute) -> Option<&TokenStream> {
    match &attr.meta {
        Meta::List(list) if list.path.is_ident("account") => Some(&list.tokens),
        _ => None,
    }
}

fn split_keys(list: TokenStream) -> Vec<Vec<TokenTree>> {
    let mut keys = vec![Vec::new()];
    for tree in list {
        if is_punct(Some(&tree), ',') {
            keys.push(Vec::new());
        } else if let Some(key) = keys.last_mut() {
            key.push(tree);
        }
    }
    keys.retain(|key| !key.is_empty());
    keys
}

/// The fields of a struct after its groups were put in place, and for each
/// field the group it came from.
pub(super) struct Flat {
    pub(super) fields: FieldsNamed,
    pub(super) groups: Vec<Option<FieldGroup>>,
}

struct Member {
    group: FieldGroup,
    fields: Vec<Field>,
}

impl Member {
    fn has(&self, name: &Ident) -> bool {
        self.fields.iter().any(|field| is_named(field, name))
    }
}

fn is_named(field: &Field, name: &Ident) -> bool {
    field.ident.as_ref().is_some_and(|ident| ident == name)
}

/// Declares the accounts of `groups` in place of the group fields of `outer`,
/// and turns `group.account` in the outer struct's checks into `account`.
/// `groups` holds one struct per group field, in declared order.
pub(super) fn flatten(
    outer: &DeriveInput,
    fields: &FieldsNamed,
    groups: &[DeriveInput],
) -> syn::Result<Flat> {
    let outer_args = InstructionArgs::parse(&outer.attrs);
    let mut members = Vec::new();
    for (group, ast) in group_fields(fields)?.into_iter().zip(groups) {
        let accounts = accounts_of(&group, ast)?;
        check_arguments(&group, &InstructionArgs::parse(&ast.attrs), &outer_args)?;
        members.push(Member {
            group,
            fields: accounts,
        });
    }
    check_names(fields, &members)?;

    let mut flat = Flat {
        fields: fields.clone(),
        groups: Vec::new(),
    };
    flat.fields.named.clear();
    let mut remaining_members = members.iter();
    for field in &fields.named {
        if as_group(field)?.is_some() {
            let Some(member) = remaining_members.next() else {
                return Err(syn::Error::new_spanned(
                    field,
                    "Naclac Error: `__accounts_with_groups!` is called only by \
                     `#[derive(Accounts)]`.",
                ));
            };
            check_scope(member, fields, &members)?;
            for account in &member.fields {
                flat.fields.named.push(account.clone());
                flat.groups.push(Some(member.group.clone()));
            }
            continue;
        }
        let mut field = field.clone();
        for attr in &mut field.attrs {
            if let Meta::List(list) = &mut attr.meta {
                if list.path.is_ident("account") {
                    list.tokens = flatten_paths(list.tokens.clone(), &members, None)?;
                }
            }
        }
        flat.fields.named.push(field);
        flat.groups.push(None);
    }
    Ok(flat)
}

/// The accounts of a group, or an error on the group field when its struct
/// holds something only an instruction's own struct can have.
fn accounts_of(group: &FieldGroup, ast: &DeriveInput) -> syn::Result<Vec<Field>> {
    let name = &ast.ident;
    let refuse = |what: &str| {
        Err(syn::Error::new(
            group.path.span(),
            format!("Naclac Error: `{name}` can't be used as a group: {what}."),
        ))
    };
    let fields = match &ast.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => fields,
            _ => return refuse("it has no named fields"),
        },
        _ => return refuse("it is not a struct"),
    };
    if fields.named.is_empty() {
        return refuse("it declares no accounts");
    }
    if ast
        .attrs
        .iter()
        .any(|attr| attr.path().is_ident("__naclac_event_cpi"))
    {
        return refuse("it has `#[event_cpi]`. Put that on the struct that takes the group");
    }
    for field in &fields.named {
        if remaining::item_type(&field.ty).is_some() {
            return refuse(
                "it has a `Remaining` field. Declare that in the struct that takes the group",
            );
        }
        if as_group(field)?.is_some() {
            return refuse("it has a group of its own. Take both groups in the outer struct");
        }
    }
    Ok(fields.named.iter().cloned().collect())
}

/// Every `#[instruction(..)]` argument of a group must be one of the outer
/// struct's, whose arguments are the ones read from the instruction data.
fn check_arguments(
    group: &FieldGroup,
    needed: &InstructionArgs,
    outer: &InstructionArgs,
) -> syn::Result<()> {
    let text = |ty: &Type| ty.to_token_stream().to_string();
    for (name, ty) in needed.names.iter().zip(&needed.types) {
        let ty = text(ty);
        let same = |(other, other_ty): (&Ident, &Type)| other == name && text(other_ty) == ty;
        if !outer.names.iter().zip(&outer.types).any(same) {
            return Err(syn::Error::new_spanned(
                &group.ident,
                format!(
                    "Naclac Error: group `{}` uses the instruction argument `{name}: {ty}`. Add \
                     it to this struct's `#[instruction(..)]`.",
                    group.ident
                ),
            ));
        }
    }
    Ok(())
}

/// Accounts are listed flat in the bumps, the IDL and the clients, so a name
/// may appear only once across the struct and its groups.
fn check_names(fields: &FieldsNamed, members: &[Member]) -> syn::Result<()> {
    let mut taken: Vec<&Ident> = Vec::new();
    taken.extend(fields.named.iter().filter_map(|f| f.ident.as_ref()));
    for member in members {
        for account in member.fields.iter().filter_map(|f| f.ident.as_ref()) {
            if taken.contains(&account) {
                return Err(syn::Error::new_spanned(
                    &member.group.ident,
                    format!(
                        "Naclac Error: account `{account}` of group `{}` has the same name as \
                         another field of this struct or its groups. Rename one of them.",
                        member.group.ident
                    ),
                ));
            }
            taken.push(account);
        }
    }
    Ok(())
}

/// A group's checks name only its own accounts, so a group means the same in
/// every struct that takes it.
fn check_scope(member: &Member, fields: &FieldsNamed, members: &[Member]) -> syn::Result<()> {
    let is_foreign = |name: &Ident| {
        !member.has(name)
            && (fields.named.iter().any(|field| is_named(field, name))
                || members.iter().any(|other| other.has(name)))
    };
    for account in &member.fields {
        for list in account.attrs.iter().filter_map(account_list) {
            for key in split_keys(list.clone()) {
                let is_key = |tree: &TokenTree| !is_punct(Some(tree), '=');
                let value: TokenStream = key.into_iter().skip_while(is_key).collect();
                if let Some(name) = first_value_name(value, &is_foreign) {
                    return Err(syn::Error::new_spanned(
                        &member.group.ident,
                        format!(
                            "Naclac Error: a check in group `{}` names `{name}`, which is not an \
                             account of the group. Move that account into the group.",
                            member.group.ident
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The first variable in `tokens`, at any depth, that `wanted` accepts.
fn first_value_name(tokens: TokenStream, wanted: &impl Fn(&Ident) -> bool) -> Option<Ident> {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    trees.iter().enumerate().find_map(|(at, tree)| match tree {
        TokenTree::Group(group) => first_value_name(group.stream(), wanted),
        TokenTree::Ident(ident) if is_variable(&trees, at) && wanted(ident) => Some(ident.clone()),
        _ => None,
    })
}

/// Whether the identifier at `at` can be a variable: not a member or path
/// segment, a called function or macro, or the name of a struct field.
fn is_variable(trees: &[TokenTree], at: usize) -> bool {
    let before = |distance: usize| at.checked_sub(distance).and_then(|index| trees.get(index));
    let is_member = is_punct(before(1), '.') && !is_punct(before(2), '.');
    let is_segment = is_punct(before(1), ':') && is_punct(before(2), ':');
    let is_called = matches!(
        trees.get(at + 1),
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis
    );
    !(is_member
        || is_segment
        || is_called
        || is_punct(trees.get(at + 1), ':')
        || is_punct(trees.get(at + 1), '!') && !is_punct(trees.get(at + 2), '='))
}

fn is_punct(tree: Option<&TokenTree>, wanted: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == wanted)
}

/// Turns every `group.account` in the tokens of an `#[account(...)]` into
/// `account`. `in_value` is `None` for the attribute's own list, where the names
/// before each `=` are keys and not accounts.
fn flatten_paths(
    tokens: TokenStream,
    members: &[Member],
    in_value: Option<bool>,
) -> syn::Result<TokenStream> {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    let mut flat = Vec::new();
    let mut value = in_value.unwrap_or(false);
    let mut at = 0;
    while let Some(tree) = trees.get(at) {
        at += 1;
        if in_value.is_none() {
            value = (value || is_punct(Some(tree), '=')) && !is_punct(Some(tree), ',');
        }
        match tree {
            TokenTree::Group(group) => {
                let inner = flatten_paths(group.stream(), members, Some(value))?;
                flat.push(regroup(group, inner));
                continue;
            }
            TokenTree::Ident(name)
                if (value || is_punct(trees.get(at), '.')) && is_variable(&trees, at - 1) =>
            {
                if let Some(member) = members.iter().find(|member| member.group.ident == *name) {
                    flat.push(TokenTree::Ident(named_account(&trees, at, name, member)?));
                    at += 2;
                    continue;
                }
            }
            _ => {}
        }
        flat.push(tree.clone());
    }
    Ok(flat.into_iter().collect())
}

/// The account in `.account` at `at`, directly after the group's name.
fn named_account(
    trees: &[TokenTree],
    at: usize,
    name: &Ident,
    member: &Member,
) -> syn::Result<Ident> {
    match (is_punct(trees.get(at), '.'), trees.get(at + 1)) {
        (true, Some(TokenTree::Ident(account))) if member.has(account) => Ok(account.clone()),
        (true, Some(TokenTree::Ident(account))) => Err(syn::Error::new_spanned(
            account,
            format!("Naclac Error: group `{name}` has no account `{account}`."),
        )),
        _ => Err(syn::Error::new_spanned(
            name,
            format!(
                "Naclac Error: `{name}` is a group, not an account. Name one of its accounts, \
                 like `{name}.account`."
            ),
        )),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/accounts/group.rs"]
mod tests;
