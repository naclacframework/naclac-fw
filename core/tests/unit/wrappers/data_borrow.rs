//! Unit tests for `src/wrappers/accounts/data_borrow`, through the `Account` wrapper that holds
//! the borrow.

use {
    crate::{
        prelude::{Address, CpiHandle, CpiHandleMut, LazyRent, NaclacError, UncheckedAccount},
        unchecked_account::tests::account_with,
        wrappers::{
            Account, Discriminator, NaclacAccount, NaclacZeroCopy, Remaining, RemainingRules,
            ToCpiHandle, ToCpiHandleMut,
        },
    },
    naclac_pod::{PodError, PodValidate},
    std::panic::{catch_unwind, AssertUnwindSafe},
};

/// The two bytes after the one-byte discriminator of `account_with`'s data, `[1, 2, 3]`.
#[derive(Clone, Copy)]
#[repr(C)]
struct Pair {
    first: u8,
    second: u8,
}

// SAFETY: two `u8` fields, with no padding and no invalid bit pattern.
unsafe impl bytemuck::Zeroable for Pair {}
unsafe impl bytemuck::Pod for Pair {}

impl PodValidate for Pair {
    fn validate_bytes(_bytes: &[u8]) -> core::result::Result<(), PodError> {
        Ok(())
    }
}

impl Discriminator for Pair {
    const DISCRIMINATOR: &'static [u8] = &[1];
}

impl NaclacZeroCopy for Pair {}

fn writable() -> UncheckedAccount {
    account_with(false, true, false, 1)
}

/// The message `f` panics with.
fn panic_message(f: impl FnOnce()) -> &'static str {
    let payload = catch_unwind(AssertUnwindSafe(f)).err().unwrap();
    *payload.downcast::<&'static str>().ok().unwrap()
}

#[test]
fn a_mutable_wrapper_blocks_every_other_borrow_until_it_is_dropped() {
    let info = writable();
    let mut pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    let copied = pair.info;
    assert!(copied.try_borrow_data().is_err());
    assert!(copied.try_borrow_mut_data().is_err());
    assert!(Account::<Pair>::try_from(&copied, 0).is_err());
    assert!(Account::<Pair>::try_from_mut(&copied, 0).is_err());
    pair.first = 9;
    drop(pair);
    assert!(info.try_borrow_mut_data().unwrap()[..] == [1u8, 9, 3]);
}

#[test]
fn read_only_wrappers_coexist_and_block_a_mutable_borrow() {
    let info = writable();
    let first = Account::<Pair>::try_from(&info, 0).ok().unwrap();
    let second = Account::<Pair>::try_from(&info, 0).ok().unwrap();
    assert!(first.first == 2 && second.second == 3);
    assert!(info.try_borrow_data().is_ok());
    assert!(info.try_borrow_mut_data().is_err());
    drop(first);
    assert!(Account::<Pair>::try_from_mut(&info, 0).is_err());
    drop(second);
    assert!(Account::<Pair>::try_from_mut(&info, 0).is_ok());
}

#[test]
fn a_wrapper_loaded_for_an_accounts_struct_is_never_released() {
    let info = writable();
    let pair = <Account<Pair> as NaclacAccount>::try_from_mut(&info, 0);
    assert!(pair.is_ok());
    drop(pair);
    assert!(info.try_borrow_data().is_err());
}

#[test]
fn a_remaining_item_releases_its_borrow_before_the_next_load() {
    let views = [writable()];
    let (program_id, rent) = (Address::new_from_array([1; 32]), LazyRent::default());
    let rules = RemainingRules {
        mutable: true,
        ..RemainingRules::default()
    };
    // SAFETY: `views` and `program_id` outlive the list.
    let list =
        unsafe { Remaining::<Account<Pair>>::new(&program_id, &[], &views, 0, rules, None, &rent) };
    let list = list.ok().unwrap();
    for _ in 0..2 {
        let mut pair = list.get(0).unwrap().ok().unwrap();
        pair.first += 1;
        assert!(list.get(0).unwrap().is_err());
    }
    assert!(views[0].try_borrow_mut_data().unwrap()[1] == 4);
}

#[test]
fn a_failed_load_takes_no_borrow() {
    let info = writable();
    info.try_borrow_mut_data().unwrap()[0] = 7;
    assert!(Account::<Pair>::try_from_mut(&info, 0).is_err());
    assert!(info.try_borrow_mut_data().is_ok());
}

#[test]
fn writing_through_a_read_only_wrapper_panics() {
    let info = writable();
    let mut pair = Account::<Pair>::try_from(&info, 0).ok().unwrap();
    let message = panic_message(|| pair.first = 9);
    assert!(message.starts_with("Naclac Error: cannot write to an account loaded read-only."));
    assert!(pair.first == 2);
}

#[test]
fn aliased_wrappers_write_to_the_same_account() {
    let info = writable();
    // SAFETY: neither wrapper's reference is kept across a write through the other.
    let (mut left, mut right) = unsafe {
        (
            <Account<Pair> as NaclacAccount>::try_from_alias(&info, 0)
                .ok()
                .unwrap(),
            <Account<Pair> as NaclacAccount>::try_from_alias(&info, 1)
                .ok()
                .unwrap(),
        )
    };
    left.first += 1;
    right.first += 1;
    assert!(left.first == 4);
    assert!(left.held_data().is_none());
}

#[test]
fn a_wrapper_reads_all_of_its_own_data() {
    let info = writable();
    let pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    assert!(pair.held_data() == Some(&[1u8, 2, 3][..]));
}

#[test]
fn reassigning_info_does_not_move_the_borrow() {
    let (info, other) = (writable(), writable());
    let mut pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    pair.info = other;
    let _data = other.try_borrow_mut_data().unwrap();
    assert!(CpiHandle::from(pair.to_cpi_handle_mut())
        .check_writable()
        .is_err());
    drop(pair);
    assert!(info.try_borrow_mut_data().is_ok());
    assert!(other.try_borrow_data().is_err());
}

#[test]
fn only_a_mutable_handle_from_the_holding_wrapper_may_be_written_by_a_cpi() {
    let info = writable();
    let mut pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    assert!(pair.to_cpi_handle().check_writable().is_err());
    assert!(CpiHandle::new(info).check_writable().is_err());
    assert!(CpiHandle::from(CpiHandleMut::new(info))
        .check_writable()
        .is_err());
    assert!(pair
        .to_cpi_handle_mut()
        .as_handle()
        .check_writable()
        .is_ok());
    drop(pair);

    let mut pair = Account::<Pair>::try_from(&info, 0).ok().unwrap();
    assert!(CpiHandle::from(pair.to_cpi_handle_mut())
        .check_writable()
        .is_err());
}

#[test]
fn a_handle_can_write_only_a_writable_account_whose_borrow_it_has() {
    let info = writable();
    assert!(CpiHandle::new(info).can_write());
    let mut pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    assert!(!pair.to_cpi_handle().can_write());
    assert!(pair.to_cpi_handle_mut().as_handle().can_write());

    let read_only = account_with(false, false, false, 1);
    assert!(!CpiHandle::new(read_only).can_write());
}

#[test]
fn the_borrow_is_released_for_the_closure_and_taken_again() {
    let info = writable();
    let mut pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    pair.with_borrow_released(|account| account.try_borrow_mut_data().unwrap()[1] = 8);
    assert!(pair.first == 8);
    assert!(info.try_borrow_data().is_err());
}

#[test]
fn a_borrow_kept_past_the_closure_panics() {
    let info = writable();
    let mut pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    let message = panic_message(|| {
        pair.with_borrow_released(|account| {
            core::mem::forget(account.try_borrow_mut_data().unwrap());
        });
    });
    assert!(message.starts_with(
        "Naclac Error: `with_borrow_released` ended with the account's data still borrowed."
    ));
}

#[cfg(feature = "pinocchio")]
#[test]
fn a_result_keeps_its_tag_outside_the_wrapper_it_holds() {
    let wrapper = core::mem::size_of::<Account<Pair>>();
    assert!(core::mem::size_of::<Option<Account<Pair>>>() > wrapper);
}

#[test]
fn a_handle_that_was_not_lent_the_borrow_does_not_resize_a_borrowed_account() {
    let info = writable();
    let guard = info.try_borrow_data().unwrap();
    let mut copy = info;
    assert!(copy.to_cpi_handle_mut().resize(5).is_err());
    drop(guard);
    assert!(info.data_len().ok() == Some(3));
}

#[cfg(feature = "pinocchio")]
#[test]
fn a_held_account_is_resized_only_through_its_own_handle() {
    let info = writable();
    let mut pair = Account::<Pair>::try_from_mut(&info, 0).ok().unwrap();
    assert!(info.resize(5).is_err());
    assert!(pair.to_cpi_handle_mut().resize(5).is_ok());
    assert!(pair.held_data() == Some(&[1u8, 2, 3, 0, 0][..]));
    pair.first = 6;
    drop(pair);
    assert!(info.try_borrow_data().unwrap()[..] == [1u8, 6, 3, 0, 0]);
}

#[test]
fn a_read_only_account_is_not_loaded_for_writing() {
    let info = account_with(false, false, false, 1);
    let read_only = Some(NaclacError::ConstraintMut.err(3));
    assert!(Account::<Pair>::try_from_mut(&info, 3).err() == read_only);
    assert!(Account::<Pair>::try_from(&info, 3).is_ok());
}
