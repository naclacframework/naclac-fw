//! Unit tests for `src/constraint.rs`.

use super::{ConstraintPhase, ConstraintRule, ConstraintRules};

const RULES: ConstraintRules = ConstraintRules {
    rules: &[
        ConstraintRule::Requires {
            key: "mint",
            needs: "owner",
            message: "mint needs owner",
        },
        ConstraintRule::InitRequires {
            key: "mint",
            needs: "authority",
            message: "creating a mint needs authority",
        },
        ConstraintRule::AnyOf {
            keys: &["mint", "decimals"],
            message: "give mint or decimals",
        },
    ],
};

#[test]
fn keys_that_follow_every_rule_pass() {
    RULES.check(&["mint", "owner"], ConstraintPhase::Check);
    RULES.check(&["mint", "owner", "authority"], ConstraintPhase::Init);
    RULES.check(&["decimals"], ConstraintPhase::Init);
}

#[test]
fn init_rules_do_not_apply_to_an_existing_account() {
    RULES.check(&["mint", "owner"], ConstraintPhase::Check);
}

#[test]
#[should_panic(expected = "mint needs owner")]
fn a_missing_required_key_panics_with_the_rules_message() {
    RULES.check(&["mint"], ConstraintPhase::Check);
}

#[test]
#[should_panic(expected = "creating a mint needs authority")]
fn a_missing_key_on_init_panics_with_the_rules_message() {
    RULES.check(&["mint", "owner"], ConstraintPhase::Init);
}

#[test]
#[should_panic(expected = "give mint or decimals")]
fn giving_none_of_the_alternatives_panics() {
    RULES.check(&["owner"], ConstraintPhase::Check);
}

#[test]
fn values_convert_to_the_type_of_their_key() {
    use {super::ConstraintValue, crate::prelude::Address};

    const DECIMALS: u8 = 6;
    let address = Address::new_from_array([7u8; 32]);
    let from_address: Address = ConstraintValue::into_value(&address);
    let literal: u64 = ConstraintValue::into_value(&(1 << 40));
    let constant: u8 = ConstraintValue::into_value(&DECIMALS);
    let flag: bool = ConstraintValue::into_value(&true);

    assert!(from_address == address);
    assert!(literal == 1 << 40);
    assert!(constant == 6);
    assert!(flag);
}

#[test]
fn an_authority_is_an_address_or_nobody() {
    use {super::ConstraintValue, crate::prelude::Address};

    let address = Address::new_from_array([7u8; 32]);
    let written: Option<Address> = ConstraintValue::into_value(&address);
    let some: Option<Address> = ConstraintValue::into_value(&Some(address));
    let nobody: Option<Address> = ConstraintValue::into_value(&None::<Address>);

    assert!(written == Some(address));
    assert!(some == Some(address));
    assert!(nobody.is_none());
}

#[test]
fn texts_and_lists_are_borrowed() {
    use {super::ConstraintValue, crate::prelude::String};

    const ALLOWED: [u16; 2] = [18, 19];
    let owned = String::from("owned");
    let from_owned: &str = ConstraintValue::into_value(&owned);
    let literal: &str = ConstraintValue::into_value(&"literal");
    let returned: &str = ConstraintValue::into_value(&owned.as_str());
    let array: &[u16] = ConstraintValue::into_value(&ALLOWED);
    let slice: &[u16] = ConstraintValue::into_value(&&ALLOWED[1..]);
    let multiplier: f64 = ConstraintValue::into_value(&1.5);

    assert!(from_owned == "owned" && returned == "owned");
    assert!(literal == "literal");
    assert!(array == [18, 19] && slice == [19]);
    assert!(multiplier == 1.5);
}

#[test]
fn the_check_runs_while_compiling() {
    const _: () = RULES.check(&["mint", "owner"], ConstraintPhase::Check);
}
