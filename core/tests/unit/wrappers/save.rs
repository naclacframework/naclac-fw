//! Unit tests for how `Account` and `InterfaceAccount` are saved on the heap layouts once the
//! account no longer belongs to the program, on `account_with`'s data `[1, 2, 3]`.

use crate::{
    prelude::{Address, NaclacError},
    unchecked_account::tests::account_with,
    wrappers::{Account, Discriminator, InterfaceAccount, NaclacAccount},
};

const PROGRAM_ID: Address = Address::new_from_array([1; 32]);

/// Not the owner of the test accounts, as after a CPI that gave them away.
const FORMER_OWNER: Address = Address::new_from_array([9; 32]);

/// `[1, first, second]` in the account.
type Owned = [u8; 2];

/// An account type of another program.
impl Discriminator for u8 {
    const DISCRIMINATOR: &'static [u8] = &[1];
    const PROGRAM_OWNED: bool = false;
}

/// Every test runs on both wrappers.
macro_rules! for_both_wrappers {
    ($($name:ident: $test:ident,)*) => {
        $(
            #[test]
            fn $name() {
                $test!(Account);
                $test!(InterfaceAccount);
            }
        )*
    };
}

macro_rules! unchanged {
    ($wrapper:ident) => {
        let info = account_with(false, true, false, 1);
        let account = $wrapper::<Owned>::try_from_mut(&info, 3).ok().unwrap();
        assert!(NaclacAccount::exit(&account, &FORMER_OWNER) == Ok(()));
        assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
    };
}

macro_rules! changed {
    ($wrapper:ident) => {
        let info = account_with(false, true, false, 1);
        let mut account = $wrapper::<Owned>::try_from_mut(&info, 3).ok().unwrap();
        account.data[0] = 5;
        let not_saved = Err(NaclacError::AccountNotSaved.err(3));
        assert!(NaclacAccount::exit(&account, &FORMER_OWNER) == not_saved);
        assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
        assert!(NaclacAccount::exit(&account, &PROGRAM_ID) == Ok(()));
        assert!(NaclacAccount::exit(&account, &FORMER_OWNER) == Ok(()));
        assert!(info.try_borrow_data().unwrap()[..] == [1u8, 5, 3]);
    };
}

macro_rules! wiped {
    ($wrapper:ident) => {
        let info = account_with(false, true, false, 1);
        let mut account = $wrapper::<Owned>::try_from_mut(&info, 3).ok().unwrap();
        account.data[0] = 5;
        info.try_borrow_mut_data().unwrap().fill(0);
        assert!(NaclacAccount::exit(&account, &FORMER_OWNER) == Ok(()));
        assert!(info.try_borrow_data().unwrap()[..] == [0u8, 0, 0]);
    };
}

for_both_wrappers! {
    an_unchanged_account_may_be_given_away: unchanged,
    changes_must_be_saved_before_an_account_is_given_away: changed,
    a_wiped_account_has_nothing_to_save: wiped,
}

#[test]
fn an_account_type_of_another_program_is_never_saved() {
    let info = account_with(false, true, false, 1);
    let mut account = Account::<u8>::try_from_mut(&info, 3).ok().unwrap();
    account.data = 5;
    assert!(NaclacAccount::exit(&account, &FORMER_OWNER) == Ok(()));
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, 2, 3]);
}
