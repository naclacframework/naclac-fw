//! Unit tests for `src/accounts/field/builtin_namespaces.rs`.

use {
    super::{namespace, resolve_filled, CREATION_ORDER, NAMESPACES, TOKEN_PROGRAM},
    crate::accounts::field::parser::{parse_struct_fields, ParsedField},
    std::path::{Path, PathBuf},
};

fn parse(fields: &str) -> Vec<ParsedField> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    parse_struct_fields(named).unwrap()
}

fn token_program_of(fields: &str) -> Result<usize, String> {
    let parsed = parse(fields);
    resolve_filled(&TOKEN_PROGRAM, &parsed[0], &parsed).map_err(|e| e.to_string())
}

const VAULT: &str = "#[account(token::mint = mint, token::authority = owner TOKEN_KEY)] \
     vault: Account<TokenAccount>, mint: Account<Mint>, owner: Signer";

fn vault_with(programs: &str, token_key: &str) -> String {
    format!("{}, {programs}", VAULT.replace(" TOKEN_KEY", token_key))
}

#[test]
fn the_only_program_field_is_the_token_program() {
    let fields = vault_with("token_program: Program<Token>", "");
    assert_eq!(token_program_of(&fields), Ok(3));
}

#[test]
fn several_program_fields_without_a_written_one_are_an_error() {
    let fields = vault_with(
        "token_program: Program<Token>, token_2022_program: Program<Token2022>",
        "",
    );
    let error = token_program_of(&fields).unwrap_err();
    assert!(error.contains("more than one field"), "{error}");
    assert!(error.contains("token_program"), "{error}");
    assert!(error.contains("token_2022_program"), "{error}");
}

#[test]
fn a_written_token_program_picks_among_several() {
    let fields = vault_with(
        "token_program: Program<Token>, token_2022_program: Program<Token2022>",
        ", token::token_program = token_2022_program",
    );
    assert_eq!(token_program_of(&fields), Ok(4));
}

#[test]
fn a_written_token_program_that_is_not_a_field_is_an_error() {
    let fields = vault_with(
        "token_program: Program<Token>",
        ", token::token_program = no_such_field",
    );
    let error = token_program_of(&fields).unwrap_err();
    assert!(error.contains("must name a field"), "{error}");
}

#[test]
fn no_program_field_is_an_error() {
    let error = token_program_of(&vault_with("system: Signer", "")).unwrap_err();
    assert!(error.contains("needs a token program"), "{error}");
}

/// Names that tie derive code to naclac's token crate. Outside
/// `src/accounts/field/builtin_namespaces.rs` and its folder they may appear only in test code.
const TOKEN_NAMES: &[&str] = &[
    "\"Token\"",
    "\"Token2022\"",
    "\"TokenInterface\"",
    "\"AssociatedToken\"",
    "token_constraints",
    "TOKEN_PROGRAM_ID",
    "TOKEN_2022_PROGRAM_ID",
    "ASSOCIATED_TOKEN_PROGRAM_ID",
    "\"token\"",
    "\"mint\"",
    "\"associated_token\"",
    "\"token_program\"",
    "\"decimals\"",
];

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn token_names_appear_only_in_the_namespace_table() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);

    let mut found = Vec::new();
    for file in files {
        let mut names = file.ancestors().filter_map(Path::file_stem);
        if names.any(|name| name == "builtin_namespaces") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        for name in TOKEN_NAMES {
            if code.contains(name) {
                found.push(format!("{}: {name}", file.display()));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_key_the_table_uses_is_a_key_of_its_namespace() {
    for ns in NAMESPACES {
        let used = ns
            .check
            .trigger
            .iter()
            .copied()
            .chain(ns.check.together.iter().map(|required| required.key));
        let created = ns.create.iter().flat_map(|create| {
            std::iter::once(create.trigger)
                .chain(create.required.iter().map(|required| required.key))
                .chain(create.forbidden.iter().map(|forbidden| forbidden.key))
        });
        for key in used.chain(created) {
            assert!(ns.keys.contains(&key), "`{}::{key}`", ns.name);
        }
    }
}

#[test]
fn every_creating_namespace_is_in_the_creation_order() {
    for name in CREATION_ORDER {
        assert!(
            namespace(name).is_some_and(|ns| ns.create.is_some()),
            "{name}"
        );
    }
    let creating = NAMESPACES.iter().filter(|ns| ns.create.is_some()).count();
    assert_eq!(creating, CREATION_ORDER.len());
}

#[test]
fn every_namespace_path_parses_as_a_rust_path() {
    for ns in NAMESPACES {
        assert!(syn::parse_str::<syn::Path>(ns.path).is_ok(), "{}", ns.name);
    }
}

#[cfg(feature = "idl-build")]
mod idl_pda {
    use {
        super::parse,
        crate::accounts::field::builtin_namespaces::{idl_pda, NAMESPACES},
        quote::ToTokens,
    };

    fn text(expr: &syn::Expr) -> String {
        expr.to_token_stream().to_string().replace(' ', "")
    }

    #[test]
    fn every_idl_pda_program_parses_as_an_expression() {
        for ns in NAMESPACES {
            if let Some(pda) = &ns.idl_pda {
                assert!(
                    syn::parse_str::<syn::Expr>(pda.program).is_ok(),
                    "{}",
                    ns.name
                );
            }
        }
    }

    fn ata_with(token_key: &str, programs: &str) -> String {
        format!(
            "#[account(associated_token::mint = mint, associated_token::authority = owner{token_key})] \
             ata: Account<TokenAccount>, mint: Account<Mint>, owner: Signer, {programs}"
        )
    }

    fn seeds_of(fields: &str) -> Result<Option<(Vec<String>, String)>, String> {
        let parsed = parse(fields);
        idl_pda(&parsed[0], &parsed)
            .map(|found| {
                found.map(|(seeds, program)| (seeds.iter().map(text).collect(), text(&program)))
            })
            .map_err(|error| error.to_string())
    }

    #[test]
    fn an_associated_token_account_is_a_pda_of_the_associated_token_program() {
        let (seeds, program) = seeds_of(&ata_with("", "token_program: Program<Token>"))
            .unwrap()
            .unwrap();
        assert_eq!(seeds, ["owner", "token_program", "mint"]);
        assert_eq!(program, "naclac_lang::prelude::ASSOCIATED_TOKEN_PROGRAM_ID");
    }

    #[test]
    fn an_associated_token_account_without_its_mint_has_no_address() {
        let error = seeds_of(
            "#[account(associated_token::authority = owner)] ata: Account<TokenAccount>, \
             owner: Signer, token_program: Program<Token>",
        )
        .unwrap_err();
        assert!(error.contains("needs `mint` to describe"), "{error}");
    }

    #[test]
    fn a_field_with_no_pda_namespace_has_none() {
        let fields = "#[account(token::mint = mint, token::authority = owner)] \
                      vault: Account<TokenAccount>, mint: Account<Mint>, owner: Signer, \
                      token_program: Program<Token>";
        assert!(seeds_of(fields).unwrap().is_none());
    }

    #[test]
    fn a_written_token_program_picks_among_several() {
        let fields = ata_with(
            ", associated_token::token_program = token_2022_program",
            "token_program: Program<Token>, token_2022_program: Program<Token2022>",
        );
        let (seeds, _) = seeds_of(&fields).unwrap().unwrap();
        assert_eq!(seeds, ["owner", "token_2022_program", "mint"]);
    }

    #[test]
    fn several_program_fields_without_a_written_one_are_an_error() {
        let fields = ata_with(
            "",
            "token_program: Program<Token>, token_2022_program: Program<Token2022>",
        );
        let error = seeds_of(&fields).unwrap_err();
        assert!(error.contains("more than one field"), "{error}");
    }
}
