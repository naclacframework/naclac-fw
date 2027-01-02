//! Unit tests for `src/accounts/field/parser/mod.rs`.

use {
    super::{parse_struct_fields, ParsedField, ReallocSpace},
    crate::accounts::field::builtin_namespaces,
};

fn parse(fields: &str) -> Vec<ParsedField> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    parse_struct_fields(named).unwrap()
}

fn error_of(fields: &str) -> String {
    parse(fields)[0]
        .parse_error
        .as_ref()
        .expect("the attribute must be rejected")
        .to_string()
}

#[test]
fn a_misspelled_key_is_rejected_instead_of_dropping_the_check() {
    let message = error_of("#[account(mut, token::authorty = vault)] a: Account<TokenAccount>");
    assert!(
        message.contains("`authorty` is not a key of `token`"),
        "{message}"
    );
    assert!(message.contains("`authority`"), "{message}");
    let message = error_of("#[account(mint::decimal = 6)] m: Account<Mint>");
    assert!(
        message.contains("`decimal` is not a key of `mint`"),
        "{message}"
    );
    let message = error_of("#[account(associated_token::owner = o)] t: Account<TokenAccount>");
    assert!(
        message.contains("`owner` is not a key of `associated_token`"),
        "{message}"
    );
}

#[test]
fn each_namespace_names_its_token_program() {
    for attr in [
        "token::token_program = tp",
        "mint::token_program = tp",
        "associated_token::token_program = tp",
    ] {
        let fields = parse(&format!("#[account({attr})] a: Account<TokenAccount>"));
        assert!(fields[0].parse_error.is_none(), "{attr}");
        let token_program = builtin_namespaces::written_token_program(&fields[0]);
        assert!(token_program.is_some(), "{attr}");
    }
}

#[test]
fn the_bare_program_key_points_to_token_program() {
    for attr in ["token::program = tp", "mint(program = tp)"] {
        let message = error_of(&format!("#[account({attr})] a: UncheckedAccount"));
        assert!(message.contains("Write `token_program` to"), "{message}");
    }
}

fn plugin_keys(field: &ParsedField) -> Vec<(String, String)> {
    use quote::ToTokens;
    field
        .plugin_constraints
        .iter()
        .map(|c| {
            (
                c.namespace.to_token_stream().to_string().replace(' ', ""),
                c.key.to_string(),
            )
        })
        .collect()
}

#[test]
fn a_namespace_this_crate_does_not_define_is_a_plugin_constraint() {
    let fields = parse(
        "#[account(mut, my_vault::fee_bps = 30, my_vault::admin = admin)] v: Account<Vault>,
         admin: Signer",
    );
    assert!(fields[0].parse_error.is_none());
    assert_eq!(
        plugin_keys(&fields[0]),
        [
            ("my_vault".to_string(), "fee_bps".to_string()),
            ("my_vault".to_string(), "admin".to_string()),
        ]
    );
    assert!(fields[0].is_mut);
}

#[test]
fn a_qualified_namespace_keeps_its_whole_path() {
    let fields = parse("#[account(defi::vault::fee_bps = 30)] v: Account<Vault>");
    assert!(fields[0].parse_error.is_none());
    assert_eq!(
        plugin_keys(&fields[0]),
        [("defi::vault".to_string(), "fee_bps".to_string())]
    );
}

#[test]
fn a_path_under_a_namespace_the_derive_defines_is_not_a_plugin() {
    for (attr, expected) in [
        ("token::mint::extra = m", "`mint` of `token`"),
        ("token(mint(extra = m))", "`mint` of `token`"),
        ("mint::pausable::extra = m", "`pausable` of `mint`"),
        ("mint(metadata(name(extra = m)))", "`name` of `metadata`"),
        ("realloc(payer(extra = m))", "`payer` of `realloc`"),
    ] {
        let message = error_of(&format!("#[account({attr})] a: Account<TokenAccount>"));
        let expected = format!("{expected} takes no keys of its own");
        assert!(message.contains(&expected), "{message}");
    }
}

#[test]
fn has_one_is_rejected_with_the_naclac_spelling() {
    let message = error_of("#[account(has_one = maker)] a: Account<A>, maker: Signer");
    assert!(message.contains("`has_one` is not supported"), "{message}");
    assert!(message.contains("`#[account(maker = maker)]`"), "{message}");
}

#[test]
fn a_named_field_relation_is_still_a_relation() {
    let fields = parse("#[account(maker = maker)] a: Account<A>, maker: Signer");
    assert!(fields[0].parse_error.is_none());
    assert_eq!(fields[0].relations.len(), 1);
}

#[test]
fn a_field_without_plugin_keys_has_none() {
    let fields = parse("#[account(mut)] a: Account<A>");
    assert!(fields[0].plugin_constraints.is_empty());
}

#[test]
fn a_documented_read_only_dup_is_accepted() {
    let fields = parse("/// SAFETY: read-only.\n#[account(dup)] a: Interface<TokenInterface>");
    assert!(fields[0].parse_error.is_none());
    assert!(fields[0].is_dup);
    assert!(!fields[0].is_mut);
}

#[test]
fn dup_needs_a_safety_comment() {
    let message = error_of("#[account(dup)] a: Interface<TokenInterface>");
    assert!(message.contains("`/// SAFETY:"), "{message}");
    let message = error_of("/// Not a reason.\n#[account(dup)] a: Interface<TokenInterface>");
    assert!(message.contains("`/// SAFETY:"), "{message}");
}

#[test]
fn dup_rejects_everything_that_writes_the_account() {
    for attr in [
        "dup, mut",
        "dup, init, payer = p",
        "dup, init_if_needed, payer = p",
        "dup, init_unchecked, payer = p",
        "dup, close = p",
        "dup, realloc = 8, realloc::payer = p",
    ] {
        let message = error_of(&format!(
            "/// SAFETY: test.\n#[account({attr})] a: Account<A>"
        ));
        assert!(message.contains("is read-only"), "{attr}: {message}");
    }
}

#[test]
fn dup_rejects_being_written_by_another_field() {
    for attr in ["close = a", "realloc = 8, realloc::payer = a"] {
        let fields = parse(&format!(
            "/// SAFETY: test.\n#[account(dup)] a: UncheckedAccount,
             #[account({attr})] b: Account<B>"
        ));
        let message = fields[0]
            .parse_error
            .as_ref()
            .expect("the attribute must be rejected")
            .to_string();
        assert!(message.contains("is read-only"), "{attr}: {message}");
    }
}

#[test]
fn dup_and_alias_are_mutually_exclusive() {
    let message = error_of("/// SAFETY: test.\n#[account(dup, unsafe(alias))] a: Account<A>");
    assert!(message.contains("mutually exclusive"), "{message}");
}

#[test]
fn realloc_grow_only_is_a_flag() {
    let fields = parse(
        "/// SAFETY: test.\n#[account(mut, realloc::any_of = [A], realloc::payer = p, \
         realloc::grow_only)] a: UncheckedAccount",
    );
    assert!(fields[0].parse_error.is_none());
    assert!(fields[0].realloc.as_ref().is_some_and(|r| r.grow_only));

    let message = error_of(
        "/// SAFETY: test.\n#[account(mut, realloc::any_of = [A], realloc::payer = p, \
         realloc::grow_only = true)] a: UncheckedAccount",
    );
    assert!(message.contains("expected `,`"), "{message}");
}

#[test]
fn realloc_zero_is_not_a_constraint() {
    let message = error_of(
        "#[account(mut, realloc = 8, realloc::payer = p, realloc::zero = true)] a: Account<A>",
    );
    assert!(
        message.contains("`zero` is not a key of `realloc`"),
        "{message}"
    );
}

#[test]
fn realloc_any_of_needs_an_unchecked_account_field() {
    let message =
        error_of("#[account(mut, realloc::any_of = [A], realloc::payer = p)] a: Account<A>");
    assert!(message.contains("be `UncheckedAccount`"), "{message}");
}

#[test]
fn an_unknown_realloc_key_lists_the_valid_ones() {
    let message = error_of(
        "#[account(mut, realloc = 8, realloc::payer = p, realloc::bogus = true)] a: Account<A>",
    );
    assert!(
        message.contains("`bogus` is not a key of `realloc`"),
        "{message}"
    );
    assert!(message.contains("`payer`"), "{message}");
}

#[test]
fn a_key_written_twice_is_rejected() {
    for attr in [
        "#[account(mut, owner = a, owner = b)]",
        "#[account(mut)] #[account(mut)]",
        "#[account(token::mint = m, token::mint = n)]",
        "#[account(my_vault::fee = 1, my_vault::fee = 2)]",
        "#[account(maker = a, maker = b)]",
    ] {
        let message = error_of(&format!("{attr} a: Account<A>"));
        assert!(message.contains("more than once"), "{attr}: {message}");
    }
}

#[test]
fn unsafe_takes_only_alias() {
    for attr in ["unsafe(alais)", "unsafe(alias, dup)"] {
        let message = error_of(&format!("#[account(mut, {attr})] a: Account<A>"));
        assert!(message.contains("takes only `alias`"), "{attr}: {message}");
    }
}

#[test]
fn alias_needs_a_mutable_field() {
    let fields = parse("#[account(unsafe(alias))] a: Account<A>");
    let message = fields[0]
        .parse_error
        .as_ref()
        .expect("the attribute must be rejected")
        .to_string();
    assert!(message.contains("Use `dup`"), "{message}");
    let fields = parse(
        "#[account(unsafe(alias))] a: Account<A>,
         #[account(close = a)] b: Account<B>",
    );
    assert!(fields[0].parse_error.is_none());
}

#[test]
fn a_field_names_its_token_program_once() {
    let message = error_of(
        "#[account(token::token_program = a, mint::token_program = b)] t: Account<TokenAccount>",
    );
    assert!(message.contains("more than once"), "{message}");
}

#[test]
fn seed_lists_past_the_pda_limits_are_rejected() {
    let seeds = vec!["b\"s\""; 16].join(", ");
    let message = error_of(&format!(
        "#[account(seeds = [{seeds}], bump)] a: Account<A>"
    ));
    assert!(
        message.contains("takes at most 15 besides the bump"),
        "{message}"
    );

    let long = "x".repeat(33);
    let message = error_of(&format!(
        "#[account(seeds = [b\"{long}\"], bump)] a: Account<A>"
    ));
    assert!(message.contains("at most 32"), "{message}");
    let message = error_of(&format!(
        "#[account(seeds = [\"{long}\"], bump)] a: Account<A>"
    ));
    assert!(message.contains("at most 32"), "{message}");

    let seeds = vec!["b\"s\""; 15].join(", ");
    let fields = parse(&format!(
        "#[account(seeds = [{seeds}], bump)] a: Account<A>"
    ));
    assert!(fields[0].parse_error.is_none());
    let fields =
        parse("#[account(seeds = [b\"01234567890123456789012345678901\"], bump)] a: Account<A>");
    assert!(fields[0].parse_error.is_none());
}

#[test]
fn a_safety_doc_is_recorded_whatever_the_type_is_called() {
    let fields = parse(
        "/// SAFETY: only the address is read.
         raw: Raw,
         plain: Raw",
    );
    assert!(fields[0].has_safety_doc);
    assert!(!fields[1].has_safety_doc);
}

#[test]
fn close_and_realloc_cannot_share_a_field() {
    let message =
        error_of("#[account(mut, close = p, realloc = 8, realloc::payer = p)] a: Account<A>");
    assert!(
        message.contains("`close` and `realloc` can't be used on the same field"),
        "{message}"
    );
}

#[test]
fn a_namespace_on_a_created_field_needs_the_key_that_creates_it() {
    for (namespace, key, attrs) in [
        ("mint", "decimals", "mint(authority = p)"),
        ("mint", "decimals", "mint::freeze_authority = p"),
        ("mint", "decimals", "mint(token_program = t)"),
        ("token", "mint", "token(authority = p)"),
        ("token", "mint", "token::token_program = t"),
        (
            "associated_token",
            "mint",
            "associated_token(authority = p)",
        ),
    ] {
        for creation in ["init", "init_if_needed", "init_unchecked"] {
            let message = error_of(&format!(
                "#[account({creation}, payer = p, {attrs})] a: Account<A>, p: Signer"
            ));
            let expected = format!("`{namespace}` on a field that creates its account");
            assert!(message.contains(&expected), "{message}");
            assert!(message.contains(&format!("needs `{key}`")), "{message}");
            assert!(message.len() <= 200, "{message}");
        }
        let existing = format!("#[account({attrs})] a: Account<A>, p: Signer");
        assert!(parse(&existing)[0].parse_error.is_none());
    }
}

#[test]
fn a_new_account_cannot_be_asked_for_what_only_an_existing_one_has() {
    let any = ["init", "init_if_needed"];
    for (creations, attrs, expected) in [
        (
            &any[..],
            "mint(decimals = 6, authority = None)",
            "`authority` of `mint` can't be `None`",
        ),
        (
            &any[..],
            "token(mint = m, authority = None)",
            "`authority` of `token` can't be `None`",
        ),
        (
            &any[..],
            "associated_token(mint = m, authority = None)",
            "`authority` of `associated_token` can't be `None`",
        ),
        (
            &any[..1],
            "token(mint = m, authority = p, delegate = None)",
            "`delegate` of `token` checks an account that already exists",
        ),
        (
            &any[..1],
            "token(mint = m, authority = p, close_authority = p)",
            "`close_authority` of `token` checks an account that already exists",
        ),
        (
            &any[1..],
            "token(mint = m, authority = p, delegate = p)",
            "`delegate` of `token` can only be `None`",
        ),
        (
            &any[1..],
            "token(mint = m, authority = p, close_authority = p)",
            "`close_authority` of `token` can only be `None`",
        ),
    ] {
        for creation in creations {
            let message = error_of(&format!(
                "#[account({creation}, payer = p, {attrs})] a: Account<A>, p: Signer"
            ));
            assert!(message.contains(expected), "{message}");
            assert!(message.len() <= 200, "{message}");
        }
        let existing = format!("#[account({attrs})] a: Account<A>, p: Signer");
        assert!(parse(&existing)[0].parse_error.is_none());
    }
}

#[test]
fn a_created_account_may_be_required_to_have_nobody_in_an_optional_role() {
    for attrs in [
        "init, payer = p, mint(decimals = 6, authority = p, freeze_authority = None)",
        "init_if_needed, payer = p, mint(decimals = 6, authority = p, freeze_authority = None)",
        "init_if_needed, payer = p, \
         token(mint = m, authority = p, delegate = None, close_authority = None)",
    ] {
        let fields = format!("#[account({attrs})] a: Account<A>, p: Signer");
        assert!(parse(&fields)[0].parse_error.is_none(), "{attrs}");
    }
}

#[test]
fn an_error_is_only_for_a_key_that_can_return_it() {
    let create = "#[account(init, payer = p, ";
    let maybe = "#[account(init_if_needed, payer = p, ";
    for (start, attrs, expected) in [
        (
            "#[account(",
            "associated_token(mint = m, authority = p, bump = 255 @ E::A)",
            "`bump` of `associated_token` can't take an error",
        ),
        (
            "#[account(",
            "my::rules::max = 5 @ E::A",
            "`max` of `my::rules` can't take an error",
        ),
        (
            create,
            "token(mint = m, authority = p @ E::A)",
            "never checks `authority`",
        ),
        (
            create,
            "mint(decimals = 6, authority = p, pausable = p @ E::A)",
            "never checks `pausable`",
        ),
        (
            maybe,
            "associated_token(mint = m @ E::A, authority = p)",
            "never checks `mint`",
        ),
    ] {
        let message = error_of(&format!("{start}{attrs})] a: Account<A>, p: Signer"));
        assert!(message.contains(expected), "{message}");
        assert!(message.len() <= 200, "{message}");
    }
    for attrs in [
        "token(mint = m @ E::A, authority = p @ E::B)",
        "mint(decimals = 6, authority = p, pausable = p @ E::A)",
        "associated_token(mint = m, authority = p, token_program = t @ E::A)",
    ] {
        let fields = format!("{maybe}{attrs})] a: Account<A>, p: Signer");
        assert!(parse(&fields)[0].parse_error.is_none(), "{attrs}");
    }
}

#[test]
fn only_one_namespace_creates_a_field() {
    let mint = "mint(decimals = 6, authority = p)";
    let token = "token(mint = m, authority = p)";
    let associated = "associated_token(mint = m, authority = p)";
    for (one, other, names) in [
        (token, associated, "`token` and `associated_token`"),
        (mint, token, "`token` and `mint`"),
        (mint, associated, "`mint` and `associated_token`"),
    ] {
        for creation in ["init", "init_if_needed"] {
            let message = error_of(&format!(
                "#[account({creation}, payer = p, {one}, {other})] a: Account<A>, p: Signer"
            ));
            assert!(message.contains(names), "{message}");
            assert!(message.len() <= 200, "{message}");
        }
    }
    let existing = format!("#[account({token}, {associated})] a: Account<A>, p: Signer");
    assert!(parse(&existing)[0].parse_error.is_none());
}

#[test]
fn a_token_program_may_be_written_beside_the_namespace_that_creates() {
    let fields = "#[account(init, payer = p, associated_token(mint = m, authority = p), \
                  token::token_program = t)] a: Account<TokenAccount>, p: Signer";
    assert!(parse(fields)[0].parse_error.is_none());
}

#[test]
fn a_key_that_takes_an_account_needs_a_required_one() {
    for (key, attrs) in [
        ("`close`", "close = p"),
        ("`payer` of `realloc`", "realloc = 8, realloc::payer = p"),
        ("`payer` of `realloc`", "realloc(space = 8, payer = p)"),
        ("`payer`", "init, payer = p"),
        ("`payer`", "init_if_needed, payer = p"),
        ("`payer`", "init_unchecked, payer = p"),
        ("`address`", "address = p"),
        ("`authority`", "mint::authority = p"),
        ("`mint`", "token(mint = p)"),
        ("`authority`", "associated_token(mint = m, authority = p)"),
        ("`token_program`", "token(token_program = p)"),
        ("`close_authority`", "mint(close_authority = p)"),
    ] {
        let optional = format!("#[account({attrs})] a: Account<A>, p: Option<Signer>");
        let message = error_of(&optional);
        assert!(
            message.contains(&format!("Error: {key} names an optional account")),
            "{message}"
        );
        let required = format!("#[account({attrs})] a: Account<A>, p: Signer");
        assert!(parse(&required)[0].parse_error.is_none());
    }
}

#[test]
fn a_realloc_payer_without_a_size_is_rejected() {
    let message = error_of("#[account(mut, realloc::payer = p)] a: Account<A>, p: Signer");
    assert!(
        message.contains("`payer` of `realloc` does nothing"),
        "{message}"
    );
}

#[test]
fn a_migration_is_sized_by_its_new_type_unless_a_size_is_written() {
    for (ty, attrs, expected) in [
        ("Migration<A, B>", "", "< B > :: SPACE"),
        ("Box<Migration<A, B>>", "", "< B > :: SPACE"),
        ("Option<Migration<A, B>>", "", "< B > :: SPACE"),
        ("Migration<A, B>", "realloc = 500,", "500"),
    ] {
        let fields = parse(&format!(
            "#[account(mut, {attrs} realloc::payer = p)] a: {ty}, p: Signer"
        ));
        assert!(fields[0].parse_error.is_none(), "{ty}");
        let Some(ReallocSpace::Expr(space)) = fields[0].realloc.as_ref().map(|r| &r.space) else {
            panic!("{ty} must be resized");
        };
        assert_eq!(quote::quote!(#space).to_string(), expected, "{ty}");
        assert!(fields[1].is_mut, "{ty}");
    }
}

#[test]
fn a_migration_needs_mut_and_a_payer() {
    for attrs in ["mut", "realloc::payer = p", "mut, realloc = 8"] {
        let message = error_of(&format!(
            "#[account({attrs})] a: Migration<A, B>, p: Signer"
        ));
        assert!(
            message.contains("needs `mut` and a `payer` in `realloc`"),
            "{attrs}: {message}"
        );
    }
}

#[test]
fn a_migration_rejects_what_does_not_apply_to_it() {
    for (key, attrs) in [
        ("init", "init, payer = p"),
        ("init_if_needed", "init_if_needed, payer = p"),
        ("init_unchecked", "init_unchecked, payer = p"),
        ("close", "mut, close = p"),
        ("dup", "dup"),
        ("unsafe(alias)", "mut, unsafe(alias)"),
        ("owner", "mut, owner = p"),
        ("any_of", "mut, realloc::any_of = [A]"),
    ] {
        let message = error_of(&format!(
            "#[account({attrs})] a: Migration<A, B>, p: Signer"
        ));
        assert!(
            message.contains(&format!("`{key}` can't be used on a `Migration` field")),
            "{message}"
        );
    }
    for key in [
        "token::mint",
        "mint::authority",
        "associated_token::authority",
    ] {
        let message = error_of(&format!(
            "#[account(mut, realloc::payer = p, {key} = p)] a: Migration<A, B>, p: Signer"
        ));
        assert!(
            message.contains("token and mint constraints can't be used on a `Migration` field"),
            "{key}: {message}"
        );
    }
}

#[test]
fn a_system_account_is_not_created_resized_or_closed_by_this_program() {
    for (key, attrs) in [
        ("init", "init, payer = p"),
        ("init_if_needed", "init_if_needed, payer = p"),
        ("init_unchecked", "init_unchecked, payer = p"),
        ("close", "mut, close = p"),
        ("realloc", "mut, realloc = 8, realloc::payer = p"),
        ("owner", "owner = p"),
    ] {
        let message = error_of(&format!("#[account({attrs})] a: SystemAccount, p: Signer"));
        assert!(
            message.contains(&format!("`{key}` can't be used on a `SystemAccount`")),
            "{message}"
        );
    }
    let fields = parse("#[account(mut, seeds = [b\"vault\"], bump)] a: SystemAccount");
    assert!(fields[0].parse_error.is_none());
}
