//! Unit tests for `src/cpi/list.rs`.

use {
    super::*,
    crate::{
        prelude::{CpiHandleMut, UncheckedAccount},
        unchecked_account::tests::account_with,
    },
};

const ALONE: Covered = Covered {
    info: false,
    borrow_check: false,
};

fn writable() -> UncheckedAccount {
    account_with(false, true, false, 1)
}

const fn metas<'a, const N: usize>() -> [MaybeUninit<CpiMeta<'a>>; N] {
    [const { MaybeUninit::uninit() }; N]
}

const fn infos<'a, const N: usize>() -> [MaybeUninit<CpiInfo<'a>>; N] {
    [const { MaybeUninit::uninit() }; N]
}

#[test]
fn accounts_are_sent_in_the_order_and_roles_they_were_pushed() {
    let account = writable();
    let address = account.address();
    let (first, second) = (CpiHandleMut::new(account), CpiHandle::new(writable()));
    let (mut metas, mut infos) = (metas::<4>(), infos::<4>());
    let mut list = CpiList::new(&mut metas, &mut infos);
    list.push(&first, true, false, ALONE).unwrap();
    list.push(&second, false, true, ALONE).unwrap();
    list.push(&first, false, false, ALONE).unwrap();

    let expected = [(true, false), (false, true), (false, false)];
    assert!(list.sent().count() == expected.len());
    for ((sent, is_writable, is_signer), role) in list.sent().zip(expected) {
        assert!(sent == address);
        assert!((is_writable, is_signer) == role);
    }
    assert!(list.infos().len() == expected.len());
}

#[test]
fn a_covered_push_leaves_out_the_info_and_the_check() {
    let account = writable();
    let handle = CpiHandle::new(account);
    let _borrow = account.try_borrow_data().unwrap();
    let (mut metas, mut infos) = (metas::<2>(), infos::<1>());
    let mut list = CpiList::new(&mut metas, &mut infos);
    let info = Covered {
        info: true,
        borrow_check: false,
    };
    assert!(list.push(&handle, true, false, info).is_err());
    let both = Covered {
        borrow_check: true,
        ..info
    };
    list.push(&handle, false, false, ALONE).unwrap();
    list.push(&handle, true, false, both).unwrap();
    assert!(list.sent().count() == 2);
    assert!(list.infos().len() == 1);
}

#[test]
fn a_borrowed_account_is_refused_only_where_the_cpi_writes_to_it() {
    let account = writable();
    let handle = CpiHandle::new(account);
    let _borrow = account.try_borrow_data().unwrap();
    let (mut metas, mut infos) = (metas::<2>(), infos::<2>());
    let mut list = CpiList::new(&mut metas, &mut infos);
    assert!(list.push(&handle, true, false, ALONE).is_err());
    assert!(list.sent().count() == 0);
    list.push(&handle, false, false, ALONE).unwrap();
    assert!(list.sent().count() == 1);
}

#[test]
fn a_lent_borrow_is_accepted_for_that_account_alone() {
    let account = writable();
    let _borrow = account.try_borrow_mut_data().unwrap();
    // SAFETY: nothing reads the data while the handle is used, and no CPI runs here.
    let mut handle = unsafe { CpiHandle::new_lent(account) };
    let (mut metas, mut infos) = (metas::<2>(), infos::<2>());
    let mut list = CpiList::new(&mut metas, &mut infos);
    list.push(&handle, true, false, ALONE).unwrap();

    let other = writable();
    let _other_borrow = other.try_borrow_mut_data().unwrap();
    handle.info = other;
    let (mut metas, mut infos) = (self::metas::<1>(), self::infos::<1>());
    assert!(CpiList::new(&mut metas, &mut infos)
        .push(&handle, true, false, ALONE)
        .is_err());
}

#[test]
fn a_full_list_refuses_one_more() {
    let handle = CpiHandle::new(writable());
    let (mut metas, mut infos) = (metas::<1>(), infos::<1>());
    let mut list = CpiList::new(&mut metas, &mut infos);
    list.push(&handle, true, false, ALONE).unwrap();
    assert!(list.push(&handle, true, false, ALONE).is_err());
    assert!(list.sent().count() == 1);
}
