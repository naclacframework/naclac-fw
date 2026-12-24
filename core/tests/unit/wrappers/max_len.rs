//! Unit tests for the `#[max_len]` check `Account` and `InterfaceAccount` make before they save.

use crate::{
    prelude::{Address, NaclacError},
    unchecked_account::tests::account_with,
    wrappers::{Account, Discriminator, InterfaceAccount, ValidateInterfaceLayout},
};

const LIMIT: u8 = 5;

/// Stands in for an account whose first byte is a length that may not pass `LIMIT`.
type Stored = [u8; 2];

impl Discriminator for Stored {
    const DISCRIMINATOR: &'static [u8] = &[1];

    fn within_max_len(&self) -> bool {
        self[0] <= LIMIT
    }
}

impl ValidateInterfaceLayout for Stored {
    const OWNERS: &'static [Address] = &[Address::new_from_array([1; 32])];
}

#[test]
fn an_account_past_its_max_len_is_not_saved() {
    let info = account_with(false, true, false, 1);
    let mut account = Account::<Stored>::try_from_mut(&info, 3).ok().unwrap();
    account.data[0] = LIMIT + 1;
    assert!(account.exit() == Err(NaclacError::CapacityExceeded.err(3)));
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
    account.data[0] = LIMIT;
    assert!(account.exit() == Ok(()));
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, LIMIT, 3]);
}

#[test]
fn an_interface_account_past_its_max_len_is_not_saved() {
    let info = account_with(false, true, false, 1);
    let mut account = InterfaceAccount::<Stored>::try_from_mut(&info, 3)
        .ok()
        .unwrap();
    account.data[0] = LIMIT + 1;
    assert!(account.exit() == Err(NaclacError::CapacityExceeded.err(3)));
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
    account.data[0] = LIMIT;
    assert!(account.exit() == Ok(()));
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, LIMIT, 3]);
}

#[test]
fn a_read_only_account_is_not_loaded_for_writing() {
    let info = account_with(false, false, false, 1);
    let read_only = Some(NaclacError::ConstraintMut.err(3));
    assert!(Account::<Stored>::try_from_mut(&info, 3).err() == read_only);
    assert!(InterfaceAccount::<Stored>::try_from_mut(&info, 3).err() == read_only);
    assert!(Account::<Stored>::try_from(&info, 3).is_ok());
}
