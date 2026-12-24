//! Unit tests for `src/wrappers/remaining.rs`.

use {
    super::{ItemCheck, Remaining, RemainingRules},
    crate::{
        error::NaclacError,
        prelude::{AccountType, Address, LazyRent, ProgramError, Result, UncheckedAccount},
        unchecked_account::tests::account_with,
        wrappers::Owner,
    },
    alloc::boxed::Box,
};

fn first_failure(
    views: &[UncheckedAccount],
    rules: RemainingRules,
    owner: Option<Address>,
) -> Option<ProgramError> {
    let program_id = Address::default();
    let rent = LazyRent::default();
    let rules = RemainingRules { owner, ..rules };
    // SAFETY: `views` and `program_id` outlive the call, and the result is dropped.
    let result = unsafe {
        Remaining::<UncheckedAccount>::new(&program_id, &[], views, 3, rules, None, &rent)
    };
    result.err()
}

fn rules() -> RemainingRules {
    RemainingRules::default()
}

#[test]
fn no_rule_accepts_every_account() {
    let views = [account_with(false, false, false, 1)];
    assert!(first_failure(&views, rules(), None).is_none());
}

#[test]
fn a_signer_rule_names_the_first_account_that_did_not_sign() {
    let views = [
        account_with(true, false, false, 1),
        account_with(false, false, false, 1),
    ];
    let rules = RemainingRules {
        signer: true,
        ..rules()
    };
    assert!(first_failure(&views, rules, None) == Some(NaclacError::ConstraintSigner.err(4)));
}

#[test]
fn a_mut_rule_names_the_first_read_only_account() {
    let views = [
        account_with(false, true, false, 1),
        account_with(false, false, false, 1),
    ];
    let rules = RemainingRules {
        mutable: true,
        ..rules()
    };
    assert!(first_failure(&views, rules, None) == Some(NaclacError::ConstraintMut.err(4)));
}

#[test]
fn an_executable_rule_names_the_first_account_that_is_not() {
    let views = [account_with(false, false, false, 1)];
    let rules = RemainingRules {
        executable: true,
        ..rules()
    };
    assert!(first_failure(&views, rules, None) == Some(NaclacError::ConstraintExecutable.err(3)));
}

#[test]
fn the_signer_check_comes_before_mut_and_executable() {
    let views = [account_with(false, false, false, 1)];
    let rules = RemainingRules {
        signer: true,
        mutable: true,
        executable: true,
        ..rules()
    };
    assert!(first_failure(&views, rules, None) == Some(NaclacError::ConstraintSigner.err(3)));
}

#[test]
fn an_owner_names_the_first_account_owned_by_someone_else() {
    let owner = Address::new_from_array([7u8; 32]);
    let owned = [account_with(false, false, false, 7)];
    assert!(first_failure(&owned, rules(), Some(owner)).is_none());

    let views = [
        account_with(false, false, false, 7),
        account_with(false, false, false, 8),
    ];
    assert!(
        first_failure(&views, rules(), Some(owner)) == Some(NaclacError::ConstraintOwner.err(4))
    );
}

fn leaked(owners: &[u8]) -> &'static [UncheckedAccount] {
    Box::leak(
        owners
            .iter()
            .map(|owner| account_with(false, false, false, *owner))
            .collect::<crate::prelude::Vec<_>>()
            .into_boxed_slice(),
    )
}

fn checked_list(
    declared: &[u8],
    owners: &[u8],
    check: Option<ItemCheck<UncheckedAccount>>,
) -> Remaining<UncheckedAccount> {
    let program_id: &'static Address = Box::leak(Box::new(Address::default()));
    let declared = leaked(declared);
    // SAFETY: every reference was leaked, so it outlives the list.
    unsafe {
        Remaining::new(
            program_id,
            declared,
            leaked(owners),
            declared.len(),
            RemainingRules::default(),
            check,
            &LazyRent::default(),
        )
    }
    .ok()
    .unwrap()
}

fn list(owners: &[u8]) -> Remaining<UncheckedAccount> {
    checked_list(&[1, 2, 3], owners, None)
}

/// Accepts an item owned by the same program as the first declared account.
fn same_owner_as_first(
    item: &UncheckedAccount,
    declared: &[AccountType],
    slot: usize,
) -> Result<()> {
    if Owner::program_owner(item) == Owner::program_owner(&declared[0]) {
        Ok(())
    } else {
        Err(NaclacError::Unauthorized.err(slot))
    }
}

fn failure(item: Option<Result<UncheckedAccount>>) -> Option<ProgramError> {
    item.unwrap().err()
}

fn owner_byte(item: crate::prelude::Result<UncheckedAccount>) -> u8 {
    AsRef::<[u8]>::as_ref(&item.ok().unwrap().owner())[0]
}

#[test]
fn the_length_and_the_raw_accounts_are_what_was_passed() {
    let items = list(&[1, 2, 3]);
    assert!(items.len() == 3 && !items.is_empty());
    assert!(items.as_slice().len() == 3);
    assert!(list(&[]).is_empty());
}

#[test]
fn items_come_back_in_the_order_given() {
    let items = list(&[7, 8, 9]);
    let owners: crate::prelude::Vec<u8> = items.iter().map(owner_byte).collect();
    assert!(owners == [7, 8, 9]);
    assert!(items.iter().len() == 3);
}

#[test]
fn get_returns_one_item_or_none_past_the_end() {
    let items = list(&[7, 8]);
    assert!(owner_byte(items.get(1).unwrap()) == 8);
    assert!(items.get(2).is_none());
}

#[test]
fn an_items_slot_follows_the_declared_accounts() {
    let items = list(&[1, 2, 3]);
    assert!(items.slot(0) == 3 && items.slot(2) == 5);
}

#[test]
fn the_item_check_sees_the_declared_accounts_and_fails_at_the_items_slot() {
    let items = checked_list(&[7, 1], &[7, 8, 7], Some(same_owner_as_first));
    assert!(failure(items.get(0)).is_none());
    assert!(failure(items.get(1)) == Some(NaclacError::Unauthorized.err(3)));
    assert!(failure(items.get(2)).is_none());
}

#[test]
fn iter_runs_the_item_check_on_each_item_and_continues_past_a_failure() {
    let items = checked_list(&[7], &[8, 7], Some(same_owner_as_first));
    let results: crate::prelude::Vec<Option<ProgramError>> =
        items.iter().map(|item| item.err()).collect();
    assert!(results == [Some(NaclacError::Unauthorized.err(1)), None]);
}

#[test]
fn the_raw_view_skips_the_item_check() {
    let items = checked_list(&[7], &[8], Some(same_owner_as_first));
    assert!(items.as_slice().len() == 1);
    assert!(failure(items.get(0)).is_some());
}

#[test]
fn a_custom_owner_error_replaces_the_default_for_the_owner_rule_only() {
    let views = [account_with(false, false, false, 1)];
    let rules = RemainingRules {
        owner_error: Some(|| ProgramError::Custom(6001)),
        ..rules()
    };
    let (held, other) = ([1; 32], [2; 32]);
    let owner = |bytes| Some(Address::new_from_array(bytes));
    assert!(first_failure(&views, rules, owner(other)) == Some(ProgramError::Custom(6001)));
    assert!(first_failure(&views, rules, owner(held)).is_none());
    let rules = RemainingRules {
        signer: true,
        ..rules
    };
    let not_signed = Some(NaclacError::ConstraintSigner.err(3));
    assert!(first_failure(&views, rules, owner(other)) == not_signed);
}
