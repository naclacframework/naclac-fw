//! Unit tests for `src/accounts/field/parser/keys.rs`.

use {
    super::{read_keys, Key},
    quote::ToTokens,
};

fn try_read(attrs: &str) -> syn::Result<Vec<Key>> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {attrs} a: A }}")).unwrap();
    read_keys(&item.fields.iter().next().unwrap().attrs)
}

fn text(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string().replace(' ', "")
}

/// Each key as `namespace|name|value|error`.
fn read(keys: &str) -> Vec<String> {
    try_read(&format!("#[account({keys})]"))
        .unwrap()
        .iter()
        .map(|key| {
            let mut parts = vec![text(&key.namespace), key.name.to_string()];
            parts.extend(key.exprs().map(text));
            parts.join("|")
        })
        .collect()
}

fn error_of(keys: &str) -> String {
    match try_read(&format!("#[account({keys})]")) {
        Ok(_) => panic!("this must be rejected: {keys}"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn both_styles_give_the_same_keys() {
    for (plain, grouped) in [
        (
            "mut, token::mint = m, token::authority = a.key",
            "mut, token(mint = m, authority = a.key)",
        ),
        (
            "token::mint = m, signer, token::authority = a",
            "token(mint = m,), signer, token(authority = a),",
        ),
        (
            "my::rules::max = 5 @ E::Max, my::rules::on",
            "my::rules(max = 5 @ E::Max, on)",
        ),
        (
            "mint::decimals = 6 @ E::A, mint::non_transferable @ E::B",
            "mint(decimals = 6 @ E::A, non_transferable @ E::B)",
        ),
        ("a::b::c = 1, a::d = 2", "a(b(c = 1), d = 2)"),
        ("a::b::c = 1", "a(b::c = 1)"),
        ("::a::b = 1", "::a(b = 1)"),
        (
            "realloc = 8 + n, realloc::payer = p",
            "realloc(space = 8 + n, payer = p)",
        ),
        (
            "realloc::any_of = [A, B], realloc::grow_only",
            "realloc(any_of = [A, B], grow_only)",
        ),
        ("seeds::program = p", "seeds(program = p)"),
    ] {
        assert_eq!(read(plain), read(grouped), "{plain}");
    }
}

#[test]
fn a_key_has_its_namespace_name_value_and_error() {
    let keys = read("mut, maker = maker @ E::Max, mint(decimals = 6), realloc = 8, unsafe(alias)");
    assert_eq!(
        keys,
        [
            "|mut",
            "|maker|maker|E::Max",
            "mint|decimals|6",
            "realloc|space|8",
            "|unsafe",
        ]
    );
}

#[test]
fn commas_and_parentheses_inside_a_value_belong_to_it() {
    let keys = read("space = Pair::<A, B>::LEN, seeds = Vault::seeds(owner, id), token(mint = m)");
    assert_eq!(
        keys,
        [
            "|space|Pair::<A,B>::LEN",
            "|seeds|Vault::seeds(owner,id)",
            "token|mint|m",
        ]
    );
}

#[test]
fn a_key_is_written_once_whichever_style_it_is_in() {
    for keys in [
        "mut, mut",
        "token::mint = a, token::mint = b",
        "token(mint = a, mint = b)",
        "token(mint = a), token(mint = b)",
        "token::mint = a, token(mint = b)",
        "realloc = 8, realloc(space = 9)",
    ] {
        let message = error_of(keys);
        assert!(message.contains("is written more than once"), "{message}");
    }
    let message = match try_read("#[account(mut)] #[account(mut)]") {
        Ok(_) => panic!("a key repeated in a second attribute must be rejected"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("`mut` is written more"), "{message}");
}

#[test]
fn an_error_names_the_key_the_same_way_in_both_styles() {
    for keys in ["mint::a = 1, mint::a = 2", "mint(a = 1, a = 2)"] {
        let message = error_of(keys);
        assert!(message.contains("`a` of `mint` is written"), "{message}");
    }
}

#[test]
fn parentheses_hold_at_least_one_key() {
    for keys in ["mint()", "mut, mint()"] {
        let message = error_of(keys);
        assert!(message.contains("`mint` has no keys"), "{message}");
    }
    let message = error_of("mint(metadata())");
    assert!(message.contains("`mint::metadata` has"), "{message}");
}

#[test]
fn a_malformed_key_is_rejected() {
    for keys in [
        "(mut)",
        "token(mint = m) = 3",
        "token(mint = m) signer",
        "token(mint =)",
        "token(::mint = m)",
        "token((mint = m))",
        "mint::(decimals = 6)",
        "unsafe::alias",
        "unsafe",
        "::maker = maker",
    ] {
        assert!(try_read(&format!("#[account({keys})]")).is_err(), "{keys}");
    }
}

#[test]
fn a_value_is_required_or_refused_as_the_key_needs() {
    for (keys, expected) in [
        ("payer", "`payer` needs a value"),
        ("token::mint", "`mint` of `token` needs a value"),
        ("token(mint)", "`mint` of `token` needs a value"),
        ("realloc", "`space` of `realloc` needs a value"),
        ("payer = p @ E", "expected `,`"),
        ("mut @ E", "expected `,`"),
    ] {
        let key = try_read(&format!("#[account({keys})]")).unwrap().remove(0);
        let message = key.expr().unwrap_err().to_string();
        assert!(message.contains(expected), "{message}");
    }
    let key = try_read("#[account(signer = true)]").unwrap().remove(0);
    assert_eq!(key.flag().unwrap_err().to_string(), "expected `,`");
}
