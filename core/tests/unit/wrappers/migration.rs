//! Unit tests for `src/wrappers/accounts/migration.rs`, on `account_with`'s data `[1, 2, 3]`,
//! which is owned by the program `[1; 32]`.

#[cfg(feature = "bytemuck")]
use crate::wrappers::{Bool, NaclacZeroCopy};
use {
    super::distinguishable,
    crate::{
        prelude::{Address, NaclacError, UncheckedAccount},
        unchecked_account::tests::account_with,
        wrappers::{Discriminator, Migration, NaclacAccount},
    },
    std::panic::{catch_unwind, AssertUnwindSafe},
};

const PROGRAM_ID: Address = Address::new_from_array([1; 32]);

/// `[1, first, second]` in the account.
type Old = [u8; 2];

/// `[2, value]` in the account. Saving a value past `LIMIT` fails on the heap layouts.
type New = [u8; 1];

const LIMIT: u8 = 5;

impl Discriminator for New {
    const DISCRIMINATOR: &'static [u8] = &[2];

    fn within_max_len(&self) -> bool {
        self[0] <= LIMIT
    }
}

#[cfg(feature = "bytemuck")]
impl Discriminator for Old {
    const DISCRIMINATOR: &'static [u8] = &[1];
}

#[cfg(feature = "bytemuck")]
impl Discriminator for [Bool; 1] {
    const DISCRIMINATOR: &'static [u8] = &[3];
}

#[cfg(feature = "bytemuck")]
impl Discriminator for [u8; 4] {
    const DISCRIMINATOR: &'static [u8] = &[4];
}

#[cfg(feature = "bytemuck")]
impl NaclacZeroCopy for [u8; 4] {}
#[cfg(feature = "bytemuck")]
impl NaclacZeroCopy for Old {}
#[cfg(feature = "bytemuck")]
impl NaclacZeroCopy for New {}
#[cfg(feature = "bytemuck")]
impl NaclacZeroCopy for [Bool; 1] {}

fn loaded(info: &UncheckedAccount) -> Migration<Old, New> {
    <Migration<Old, New> as NaclacAccount>::try_from_mut(info, 3)
        .ok()
        .unwrap()
}

/// The account's data, read past the borrow a zero-copy account holds until the program exits.
fn data(info: &UncheckedAccount) -> [u8; 3] {
    // SAFETY: the tests keep no reference into the data.
    #[cfg(feature = "bytemuck")]
    let data = unsafe { &*info.data_raw() };
    // SAFETY: as above.
    #[cfg(not(feature = "bytemuck"))]
    let data = unsafe { info.read_data() }.ok().unwrap();
    [data[0], data[1], data[2]]
}

#[test]
fn an_account_is_read_as_the_old_type_and_stored_as_the_new_one() {
    let info = account_with(false, true, false, 1);
    let mut account = loaded(&info);
    let second = account[1];
    assert!(second == 3);
    let new = account.migrate([second]).ok().unwrap();
    new[0] += 1;
    assert!(account.check_migrated() == Ok(()));
    assert!(NaclacAccount::exit(&account, &PROGRAM_ID) == Ok(()));
    assert!(data(&info) == [2, 4, 0]);
}

#[test]
fn an_account_that_was_not_migrated_fails() {
    let info = account_with(false, true, false, 1);
    let account = loaded(&info);
    let not_migrated = Err(NaclacError::AccountNotMigrated.err(3));
    assert!(account.check_migrated() == not_migrated);
    assert!(NaclacAccount::exit(&account, &PROGRAM_ID) == not_migrated);
    assert!(data(&info) == [1, 2, 3]);
}

#[test]
fn a_second_migration_fails_and_keeps_the_first() {
    let info = account_with(false, true, false, 1);
    let mut account = loaded(&info);
    assert!(account.migrate([4]).is_ok());
    let again = account.migrate([5]).err();
    assert!(again == Some(NaclacError::AccountAlreadyMigrated.err(3)));
    assert!(NaclacAccount::exit(&account, &PROGRAM_ID) == Ok(()));
    assert!(data(&info) == [2, 4, 0]);
}

#[test]
fn a_migrated_account_is_not_loaded_as_the_old_type() {
    let info = account_with(false, true, false, 1);
    info.try_borrow_mut_data().unwrap()[0] = 2;
    let error = <Migration<Old, New> as NaclacAccount>::try_from_mut(&info, 3).err();
    assert!(error == Some(NaclacError::InvalidAccountDiscriminator.err(3)));
}

#[test]
fn an_account_given_to_another_program_must_have_been_saved() {
    let info = account_with(false, true, false, 1);
    let mut account = loaded(&info);
    assert!(account.migrate([4]).is_ok());
    let another_program = Address::new_from_array([9; 32]);
    let saved = NaclacAccount::exit(&account, &another_program);
    if cfg!(feature = "bytemuck") {
        assert!(saved == Ok(()));
        assert!(data(&info) == [2, 4, 0]);
    } else {
        assert!(saved == Err(NaclacError::AccountNotSaved.err(3)));
        assert!(data(&info) == [1, 2, 3]);
        assert!(NaclacAccount::exit(&account, &PROGRAM_ID) == Ok(()));
        assert!(NaclacAccount::exit(&account, &another_program) == Ok(()));
        assert!(data(&info) == [2, 4, 0]);
    }
}

#[cfg(not(feature = "bytemuck"))]
#[test]
fn a_value_past_its_max_len_is_never_stored() {
    let info = account_with(false, true, false, 1);
    let mut account = loaded(&info);
    assert!(account.migrate([LIMIT + 1]).is_ok());
    let error = NaclacAccount::exit(&account, &PROGRAM_ID);
    assert!(error == Err(NaclacError::CapacityExceeded.err(3)));
    assert!(data(&info) == [1, 2, 3]);
}

#[cfg(feature = "bytemuck")]
#[test]
fn a_malformed_value_is_never_stored() {
    let info = account_with(false, true, false, 1);
    let mut account = <Migration<Old, [Bool; 1]> as NaclacAccount>::try_from_mut(&info, 3)
        .ok()
        .unwrap();
    let malformed: [Bool; 1] = bytemuck::cast([7u8]);
    assert!(account.migrate(malformed).is_err());
    assert!(account[0] == 2);
    assert!(account.check_migrated().is_err());
    assert!(data(&info) == [1, 2, 3]);
}

#[cfg(feature = "bytemuck")]
#[test]
fn a_new_type_past_the_end_of_the_account_is_never_stored() {
    let info = account_with(false, true, false, 1);
    let mut account = <Migration<Old, [u8; 4]> as NaclacAccount>::try_from_mut(&info, 3)
        .ok()
        .unwrap();
    let error = account.migrate([9; 4]).err();
    assert!(error == Some(NaclacError::AccountDataTooSmall.err(3)));
    assert!(data(&info) == [1, 2, 3]);
}

#[test]
fn reading_an_old_field_after_the_migration_panics() {
    let info = account_with(false, true, false, 1);
    let mut account = loaded(&info);
    assert!(account.migrate([4]).is_ok());
    let payload = catch_unwind(AssertUnwindSafe(|| account[0])).err().unwrap();
    let message = *payload.downcast::<&'static str>().ok().unwrap();
    assert!(message.starts_with("Naclac Error: this account is already migrated"));
}

#[cfg(feature = "bytemuck")]
#[test]
fn the_borrow_passes_from_the_old_account_to_the_new_one() {
    let info = account_with(false, true, false, 1);
    let mut account = loaded(&info);
    assert!(info.try_borrow_data().is_err());
    assert!(account.migrate([4]).is_ok());
    assert!(info.try_borrow_data().is_err());
    assert!(account.held_data() == Some(&[2u8, 4, 0][..]));
}

#[test]
fn a_discriminator_may_not_start_with_the_other_one() {
    assert!(distinguishable(&[1], &[2]));
    assert!(distinguishable(&[1, 2], &[1, 3]));
    assert!(!distinguishable(&[1], &[1]));
    assert!(!distinguishable(&[1], &[1, 2]));
    assert!(!distinguishable(&[1, 2], &[1]));
    assert!(!distinguishable(&[], &[1]));
}
