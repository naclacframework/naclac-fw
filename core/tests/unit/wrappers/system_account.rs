//! Unit tests for `src/wrappers/system_account.rs`.

use crate::{
    prelude::{NaclacError, SYSTEM_PROGRAM_ID},
    unchecked_account::tests::account_with,
    wrappers::{NaclacAccount, SystemAccount, ToUncheckedAccount},
};

#[test]
fn only_an_account_of_the_system_program_is_accepted() {
    let system = account_with(false, true, false, 0);
    assert!(system.owner() == SYSTEM_PROGRAM_ID);
    let account = SystemAccount::try_from(&system, 2).ok().unwrap();
    assert!(account.address() == system.address());
    assert!(account.to_unchecked_account().lamports() == Ok(42));

    let other = account_with(false, true, false, 1);
    let error = SystemAccount::try_from(&other, 2).err();
    assert!(error == Some(NaclacError::ConstraintOwner.err(2)));
}

#[test]
fn its_owner_is_not_taken_as_proof_of_a_pda() {
    const { assert!(!<SystemAccount as NaclacAccount>::OWNER_VALIDATED) };
}
