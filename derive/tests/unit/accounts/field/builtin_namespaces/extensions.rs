//! Unit tests for `src/accounts/field/builtin_namespaces/extensions.rs`.

use {
    super::{Created, Value, MINT_EXTENSIONS, TOKEN_EXTENSIONS},
    crate::accounts::field::{
        checks::generate_security_checks,
        parser::{parse_struct_fields, ParsedField},
    },
    std::collections::HashSet,
};

const INTO_VALUE: &str = "naclac_lang::prelude::ConstraintValue::into_value";

fn parse(fields: &str) -> Vec<ParsedField> {
    let item: syn::ItemStruct = syn::parse_str(&format!("struct S {{ {fields} }}")).unwrap();
    let syn::Fields::Named(named) = &item.fields else {
        panic!("a struct with named fields");
    };
    parse_struct_fields(named).unwrap()
}

/// The error of a mint field with `kind` and the keys `extensions` of `mint`, if any.
fn mint_error(kind: &str, extensions: &str) -> Option<String> {
    let keys = format!("mint(decimals = 6, authority = owner, {extensions})");
    let fields = parse(&format!(
        "#[account({kind} {keys})] mint: Account<Mint>, owner: Signer, payer: Signer"
    ));
    let error = fields[0].parse_error.as_ref();
    error.map(ToString::to_string)
}

const INIT: &str = "init, payer = payer,";
const INIT_IF_NEEDED: &str = "init_if_needed, payer = payer,";
const METADATA: &str = "metadata(name = NAME, symbol = SYMBOL, uri = URI, update_authority = None)";

fn rejected(kind: &str, extensions: &str, expected: &str) {
    let error = mint_error(kind, extensions);
    let error = error.unwrap_or_else(|| panic!("`{extensions}` must be rejected"));
    assert!(error.contains(expected), "{error}");
    assert!(error.len() <= 200, "{error}");
}

fn check_code(fields: &str) -> String {
    let parsed = parse(fields);
    let (_, checks) = generate_security_checks(&parsed[0], &parsed, &[]);
    checks.to_string().replace(' ', "")
}

#[test]
fn a_key_is_in_the_table_once() {
    for extensions in [MINT_EXTENSIONS, TOKEN_EXTENSIONS] {
        let mut names = HashSet::new();
        for extension in extensions {
            assert!(names.insert(extension.name), "{}", extension.name);
            let keys: HashSet<&str> = extension.key_names().into_iter().collect();
            assert!(keys.len() == extension.keys.len(), "{}", extension.name);
        }
    }
}

#[test]
fn the_pointer_of_what_follows_the_mint_is_an_extension() {
    for extension in MINT_EXTENSIONS {
        let Created::After { pointer, .. } = &extension.created else {
            continue;
        };
        let pointer = MINT_EXTENSIONS.iter().find(|ext| ext.name == *pointer);
        let pointer = pointer.expect("the pointer is in the table");
        assert!(matches!(pointer.created, Created::Before { .. }));
        assert!(pointer.keys[0].value == Value::OptAddress);
        assert!(pointer.keys[0].name.ends_with("_address"));
    }
}

#[test]
fn a_key_that_cannot_be_checked_needs_plain_init() {
    for (extensions, key) in [
        (METADATA, "`name` of `metadata`"),
        (
            "group(max_size = 5, update_authority = None)",
            "`max_size` of `group`",
        ),
        (
            "interest_bearing(rate = 5, rate_authority = None)",
            "`rate`",
        ),
        (
            "group_member(group = g, group_update_authority = owner)",
            "`group`",
        ),
    ] {
        rejected("", extensions, key);
        rejected(INIT_IF_NEEDED, extensions, key);
        rejected(INIT_IF_NEEDED, extensions, "only for a field with `init`");
        assert_eq!(mint_error(INIT, extensions), None);
    }
    let without_rate = "interest_bearing(rate_authority = None)";
    rejected(INIT_IF_NEEDED, without_rate, "`rate` of `interest_bearing`");
    assert_eq!(mint_error("", without_rate), None);
}

#[test]
fn allowed_extensions_is_not_for_a_new_mint() {
    let key = "allowed_extensions = ALLOWED";
    rejected(INIT, key, "`init` creates a new one");
    assert_eq!(mint_error(INIT_IF_NEEDED, key), None);
    assert_eq!(mint_error("", key), None);
}

#[test]
fn a_new_mint_needs_an_address_where_token_2022_does() {
    for key in ["permanent_delegate", "pausable", "permissioned_burn"] {
        let none = format!("{key} = None");
        rejected(INIT, &none, "needs an address");
        rejected(INIT_IF_NEEDED, &none, "needs an address");
        assert_eq!(mint_error("", &none), None);
        assert_eq!(mint_error(INIT, &format!("{key} = owner")), None);
    }
}

#[test]
fn a_mint_shows_its_amounts_in_one_way() {
    let both = "interest_bearing(rate_authority = None), scaled_ui_amount(authority = None)";
    rejected("", both, "can't have both");
}

#[test]
fn an_extension_needs_the_keys_that_create_the_account() {
    for (field, expected) in [
        (
            "mint(non_transferable)",
            "creates its account needs `decimals`",
        ),
        ("token(immutable_owner)", "creates its account needs `mint`"),
    ] {
        let fields = parse(&format!(
            "#[account({INIT} {field})] made: Account<Made>, payer: Signer"
        ));
        let error = fields[0].parse_error.as_ref().unwrap().to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn every_key_of_a_new_extension_is_required() {
    rejected(
        INIT,
        "metadata(name = NAME, symbol = SYMBOL, uri = URI)",
        "`metadata` of a new mint needs `update_authority`. Write `None` for nobody.",
    );
    rejected(
        INIT,
        "transfer_fee(basis_points = 5, config_authority = None, \
         withdraw_withheld_authority = None)",
        "`transfer_fee` of a new mint needs `maximum_fee`.",
    );
    rejected(
        INIT_IF_NEEDED,
        "transfer_hook(program_id = hook)",
        "`transfer_hook` of a new mint needs `authority`. Write `None` for nobody.",
    );
    assert_eq!(mint_error("", "transfer_hook(program_id = hook)"), None);
}

#[test]
fn a_flag_takes_no_value_and_the_other_keys_need_one() {
    rejected("", "non_transferable = true", "expected `,`");
    rejected("", "close_authority", "needs a value");
}

#[test]
fn a_misspelled_extension_key_is_rejected() {
    let keys = "`name`, `symbol`, `uri`, `update_authority`";
    let misspelled = "metadata(nmae = NAME)";
    rejected("", misspelled, "`nmae` is not a key of `metadata`");
    rejected("", misspelled, keys);
    let misspelled = "metadta(name = NAME)";
    rejected("", misspelled, "`metadta` of `mint` takes no keys");
    rejected("", "metadata = NAME", "`metadata` is not a key of `mint`");
}

#[test]
fn a_new_mint_takes_its_values_from_required_accounts() {
    let fields = parse(
        "#[account(init, payer = payer, mint(decimals = 6, authority = payer, \
         close_authority = closer))] mint: Account<Mint>, payer: Signer, closer: Option<Signer>",
    );
    let error = fields[0].parse_error.as_ref().unwrap().to_string();
    assert!(
        error.contains("`close_authority` names an optional account"),
        "{error}"
    );
}

#[test]
fn an_existing_mint_is_checked_after_its_own_constraint() {
    let code = check_code(
        "#[account(mint(close_authority = None, transfer_hook(program_id = hook), \
         non_transferable, default_account_state = AccountState::Frozen))] \
         mint: InterfaceAccount<Mint>, hook: Signer",
    );
    let own = code.find("AccountConstraint<_>>::check(&mint,");
    let extensions = code.find("extensions::check_mint(&mint,|__extensions|{");
    assert!(own.is_some() && own < extensions, "{code}");
    for expected in [
        "__extensions.close_authority(__ext_close_authority)?;".to_string(),
        "__extensions.transfer_hook_program_id(__ext_transfer_hook_program_id)?;".to_string(),
        "__extensions.non_transferable()?;".to_string(),
        "__extensions.default_account_state(__ext_default_account_state)?;".to_string(),
        format!("{INTO_VALUE}(&::core::option::Option::<naclac_lang::prelude::Address>::None)"),
        format!("{INTO_VALUE}(&hook)"),
        ".map_err(|e|e.err(0usize))?;".to_string(),
    ] {
        assert!(code.contains(&expected), "{expected}\n{code}");
    }
}

#[test]
fn an_extension_key_with_an_error_of_its_own_returns_it() {
    let code = check_code(
        "#[account(mint(close_authority = None @ E::Close, pausable = None, \
         non_transferable @ E::Transferable))] mint: InterfaceAccount<Mint>",
    );
    let own = |call: &str, error: &str| {
        format!(
            "iflet::core::result::Result::Err(__error)=__extensions.{call}{{\
             if__error==naclac_lang::prelude::NaclacError::ConstraintTokenExtension{{\
             __own_error=::core::option::Option::Some({error}.into());}}\
             return::core::result::Result::Err(__error);}}"
        )
    };
    for expected in [
        own("close_authority(__ext_close_authority)", "E::Close"),
        own("non_transferable()", "E::Transferable"),
        "__extensions.pausable(__ext_pausable)?;".to_string(),
        ".map_err(|e|__own_error.unwrap_or_else(||e.err(0usize)))?;".to_string(),
    ] {
        assert!(code.contains(&expected), "{expected}\n{code}");
    }
    let plain = check_code("#[account(mint(pausable = None))] mint: InterfaceAccount<Mint>");
    assert!(!plain.contains("__own_error"), "{plain}");
}

#[test]
fn a_token_account_is_checked_for_its_fixed_owner() {
    let code = check_code("#[account(token(immutable_owner))] vault: Account<TokenAccount>");
    for expected in [
        "AccountConstraint<_>>::check(&vault,",
        "extensions::check_token(&vault,",
        "__extensions.immutable_owner()?;",
    ] {
        assert!(code.contains(expected), "{expected}\n{code}");
    }
}

#[test]
fn a_mint_without_extension_keys_is_checked_as_before() {
    let code = check_code("#[account(mint(decimals = 6))] mint: Account<Mint>");
    assert!(!code.contains("extensions"), "{code}");
}

#[test]
fn a_new_mint_is_not_checked_against_what_created_it() {
    let keys = "mint(decimals = 6, authority = payer, close_authority = payer)";
    let rest = "mint: Account<Mint>, payer: Signer";
    let created = check_code(&format!("#[account({INIT} {keys})] {rest}"));
    assert!(!created.contains("check_mint"), "{created}");
    let maybe = check_code(&format!("#[account({INIT_IF_NEEDED} {keys})] {rest}"));
    assert!(maybe.contains("check_mint"), "{maybe}");
}
