//! Unit tests for `src/token/batch`: every step against the official builder of its instruction,
//! and the layout of a whole batch.

use {
    super::*,
    crate::{
        prelude::CpiHandleMut,
        test_support::{account, key},
        token::AuthorityType,
    },
    solana_instruction::Instruction,
    spl_token_2022_interface::{instruction as official, ID},
};

/// An account's address, whether it signs and whether it is writable.
type Meta = ([u8; 32], bool, bool);

const START: Place = Place {
    index: 0,
    is_certain: true,
};

/// The accounts and the data `steps` would send.
fn written<S: BatchSteps>(steps: &S) -> (Vec<Meta>, Vec<u8>) {
    let mut metas = Vec::with_capacity(S::ACCOUNTS);
    let mut infos = Vec::with_capacity(S::ACCOUNTS);
    let mut accounts = CpiList::new(metas.spare_capacity_mut(), infos.spare_capacity_mut());
    steps
        .write_accounts(START, &Whole(steps), &mut accounts)
        .unwrap();
    let accounts = accounts.sent().map(|(address, is_writable, is_signer)| {
        let address = address.to_bytes();
        (address, is_signer, is_writable)
    });

    let mut data = Vec::with_capacity(S::DATA_LEN);
    let mut data = Bytes::new(data.spare_capacity_mut());
    steps.write_data(&mut data).unwrap();
    (accounts.collect(), data.written().to_vec())
}

fn metas(instruction: &Instruction) -> Vec<Meta> {
    let accounts = instruction.accounts.iter();
    accounts
        .map(|meta| (meta.pubkey.to_bytes(), meta.is_signer, meta.is_writable))
        .collect()
}

/// Asserts that `step` is written as `instruction`, and that a batch reserves exactly the room it
/// takes, or `spare` bytes more.
fn assert_step<S: BatchSteps>(step: S, spare: usize, instruction: Instruction) {
    let (accounts, data) = written(&step);
    assert!(accounts == metas(&instruction));
    assert!(accounts.len() == S::ACCOUNTS);
    assert!(usize::from(data[0]) == accounts.len());
    assert!(usize::from(data[1]) == data.len() - 2);
    assert!(data[2..] == instruction.data[..]);
    assert!(data.len() + spare == S::DATA_LEN);
}

fn handle(seed: u8) -> CpiHandle<'static> {
    CpiHandle::new(account(key(seed), key(9), &[]))
}

fn handle_mut(seed: u8) -> CpiHandleMut<'static> {
    CpiHandleMut::new(account(key(seed), key(9), &[]))
}

const AMOUNT: u64 = 0x0102_0304_0506_0708;

#[test]
fn a_step_that_moves_an_amount_is_the_official_instruction() {
    let a = [1u8; 32].into();
    let b = [2u8; 32].into();
    let c = [3u8; 32].into();
    let d = [4u8; 32].into();
    let (first, second, third) = (&handle_mut(1), &handle_mut(2), &handle_mut(3));
    let (mint, authority, last) = (&handle(2), &handle(3), &handle(4));
    let amount = AMOUNT;
    let decimals = 6;

    assert_step(
        TransferCheckedStep {
            from: first,
            mint,
            to: third,
            authority: last,
            amount,
            decimals,
        },
        0,
        official::transfer_checked(&ID, &a, &b, &c, &d, &[], amount, decimals).unwrap(),
    );
    assert_step(
        MintToStep {
            mint: first,
            to: second,
            authority,
            amount,
        },
        0,
        official::mint_to(&ID, &a, &b, &c, &[], amount).unwrap(),
    );
    assert_step(
        MintToCheckedStep {
            mint: first,
            to: second,
            authority,
            amount,
            decimals,
        },
        0,
        official::mint_to_checked(&ID, &a, &b, &c, &[], amount, decimals).unwrap(),
    );
    assert_step(
        BurnStep {
            from: first,
            mint: second,
            authority,
            amount,
        },
        0,
        official::burn(&ID, &a, &b, &c, &[], amount).unwrap(),
    );
    assert_step(
        BurnCheckedStep {
            from: first,
            mint: second,
            authority,
            amount,
            decimals,
        },
        0,
        official::burn_checked(&ID, &a, &b, &c, &[], amount, decimals).unwrap(),
    );
    assert_step(
        ApproveStep {
            to: first,
            delegate: mint,
            authority,
            amount,
        },
        0,
        official::approve(&ID, &a, &b, &c, &[], amount).unwrap(),
    );
    assert_step(
        ApproveCheckedStep {
            to: first,
            mint,
            delegate: authority,
            authority: last,
            amount,
            decimals,
        },
        0,
        official::approve_checked(&ID, &a, &b, &c, &d, &[], amount, decimals).unwrap(),
    );
    for (amount, spare) in [(Some(amount), 0), (None, 8)] {
        assert_step(
            UnwrapLamportsStep {
                source: first,
                destination: second,
                authority,
                amount,
            },
            spare,
            official::unwrap_lamports(&ID, &a, &b, &c, &[], amount).unwrap(),
        );
    }
}

#[test]
fn a_step_that_changes_an_account_is_the_official_instruction() {
    let a = [1u8; 32].into();
    let b = [2u8; 32].into();
    let c = [3u8; 32].into();
    let (new, owner) = (key(2), key(3));
    let (first, second) = (&handle_mut(1), &handle_mut(2));
    let (mint, authority) = (&handle(2), &handle(3));

    assert_step(
        RevokeStep {
            source: first,
            authority,
        },
        0,
        official::revoke(&ID, &a, &c, &[]).unwrap(),
    );
    assert_step(
        CloseAccountStep {
            account: first,
            destination: second,
            authority,
        },
        0,
        official::close_account(&ID, &a, &b, &c, &[]).unwrap(),
    );
    assert_step(
        SyncNativeStep {
            native_token: first,
        },
        0,
        official::sync_native(&ID, &a).unwrap(),
    );
    assert_step(
        InitializeAccountStep {
            account: first,
            mint,
            owner: &owner,
        },
        0,
        official::initialize_account3(&ID, &a, &b, &c).unwrap(),
    );
    assert_step(
        InitializeMintStep {
            mint: first,
            decimals: 6,
            mint_authority: &new,
            freeze_authority: Some(&owner),
        },
        0,
        official::initialize_mint2(&ID, &a, &b, Some(&c), 6).unwrap(),
    );
    assert_step(
        FreezeAccountStep {
            account: first,
            mint,
            authority,
        },
        0,
        official::freeze_account(&ID, &a, &b, &c, &[]).unwrap(),
    );
    assert_step(
        ThawAccountStep {
            account: first,
            mint,
            authority,
        },
        0,
        official::thaw_account(&ID, &a, &b, &c, &[]).unwrap(),
    );
    assert_step(
        WithdrawExcessLamportsStep {
            source: first,
            destination: second,
            authority,
        },
        0,
        official::withdraw_excess_lamports(&ID, &a, &b, &c, &[]).unwrap(),
    );
    for (is_set, spare) in [(true, 0), (false, 32)] {
        assert_step(
            SetAuthorityStep {
                account_or_mint: first,
                current_authority: authority,
                authority_type: AuthorityType::CloseAccount,
                new_authority: is_set.then_some(&new),
            },
            spare,
            official::set_authority(
                &ID,
                &a,
                is_set.then_some(&b),
                official::AuthorityType::CloseAccount,
                &c,
                &[],
            )
            .unwrap(),
        );
    }
}

#[test]
fn steps_are_written_one_after_another_and_a_none_is_left_out() {
    let (native, other) = (&handle_mut(1), &handle_mut(2));
    let authority = &handle(3);
    let sync = SyncNativeStep {
        native_token: native,
    };
    let revoke = RevokeStep {
        source: other,
        authority,
    };
    let steps = (sync, Some(revoke), None::<RevokeStep<'_>>, [sync; 2]);

    let (accounts, data) = written(&steps);
    let native = ([1; 32], false, true);
    let revoked = [([2; 32], false, true), ([3; 32], true, false)];
    assert!(accounts == [native, revoked[0], revoked[1], native, native]);
    assert!(data == [1, 1, 17, 2, 1, 5, 1, 1, 17, 1, 1, 17]);
    assert!(accounts_of(&steps) == 7);
}

/// How many accounts are described when `steps` are matched with each other, and when they are not.
fn described<S: BatchSteps>(steps: &S) -> (usize, usize) {
    fn count<S: BatchSteps>(steps: &S, batch: &impl Cover) -> usize {
        let mut metas = Vec::with_capacity(S::ACCOUNTS);
        let mut infos = Vec::with_capacity(S::ACCOUNTS);
        let mut accounts = CpiList::new(metas.spare_capacity_mut(), infos.spare_capacity_mut());
        steps.write_accounts(START, batch, &mut accounts).unwrap();
        accounts.infos().len()
    }
    (count(steps, &Whole(steps)), count(steps, &Unmatched))
}

#[test]
fn an_account_of_several_steps_is_described_once() {
    let (vault, receiver) = (&handle_mut(1), &handle_mut(2));
    let owner = &handle_mut(3);
    let revoke = RevokeStep {
        source: vault,
        authority: owner,
    };
    let close = CloseAccountStep {
        account: vault,
        destination: receiver,
        authority: owner,
    };
    assert!(described(&(revoke, close)) == (3, 5));
    assert!(described(&(close, close, close)) == (3, 9));
    assert!(described(&((revoke, revoke), close)) == (3, 7));
}

#[test]
fn a_step_that_may_be_left_out_is_not_relied_on() {
    let (vault, receiver) = (&handle_mut(1), &handle_mut(2));
    let owner = &handle_mut(3);
    let revoke = RevokeStep {
        source: vault,
        authority: owner,
    };
    let close = CloseAccountStep {
        account: vault,
        destination: receiver,
        authority: owner,
    };
    assert!(described(&(Some(revoke), close)) == (3, 5));
    assert!(described(&(None::<RevokeStep<'_>>, close)) == (3, 3));
    assert!(described(&(Some(revoke), Some(close))) == (5, 5));
    assert!(described(&([revoke; 2], close)) == (3, 7));
    assert!(described(&(revoke.when(true), close)) == (3, 5));
    assert!(described(&(revoke.when(false), close)) == (3, 3));
    assert!(described(&(revoke.when(true), close.when(true))) == (5, 5));
    assert!(described(&[revoke; 2]) == (4, 4));
}

#[test]
fn an_account_only_a_later_step_writes_to_is_still_checked() {
    let account = account(key(1), key(9), &[]);
    let vault = &CpiHandleMut::new(account);
    let other = &handle_mut(2);
    let _borrow = account.try_borrow_data().unwrap();
    let steps = (
        RevokeStep {
            source: other,
            authority: vault,
        },
        RevokeStep {
            source: vault,
            authority: other,
        },
    );
    let mut metas = Vec::with_capacity(4);
    let mut infos = Vec::with_capacity(4);
    let mut accounts = CpiList::new(metas.spare_capacity_mut(), infos.spare_capacity_mut());
    let written = steps.write_accounts(START, &Whole(&steps), &mut accounts);
    assert!(written.is_err());
}

#[test]
fn a_condition_sends_the_steps_or_leaves_them_out() {
    let native_token = &handle_mut(1);
    let sync = SyncNativeStep { native_token };
    assert!(written(&(sync, sync).when(true)) == written(&(sync, sync)));
    let (accounts, data) = written(&(sync, sync).when(false));
    assert!(accounts.is_empty() && data.is_empty());
}

fn accounts_of<S: BatchSteps>(_: &S) -> usize {
    S::ACCOUNTS
}

#[test]
fn a_batch_with_no_step_to_send_is_refused() {
    let program = handle(8);
    let none = None::<SyncNativeStep<'_>>;
    let refused = |result: Result<()>| matches!(result, Err(ProgramError::InvalidArgument));
    assert!(refused(send_batch(program, &none, &[])));
    assert!(refused(send_batch(program, &(none, [none; 3]), &[])));
    assert!(refused(send_batch(program, &[none; 0], &[])));
    let native_token = &handle_mut(1);
    let sync = SyncNativeStep { native_token };
    assert!(refused(send_batch(program, &sync.when(false), &[])));
}

#[test]
fn full_data_refuses_more_and_keeps_what_it_has() {
    let mut room = [MaybeUninit::uninit(); 3];
    let mut bytes = Bytes::new(&mut room);
    bytes.push(1).unwrap();
    assert!(bytes.extend(&[2, 3, 4]).is_err());
    assert!(bytes.written() == [1]);
    bytes.extend(&[2, 3]).unwrap();
    assert!(bytes.push(4).is_err());
    assert!(bytes.written() == [1, 2, 3]);
}

#[test]
fn a_mut_handle_is_taken_where_a_read_only_one_is() {
    let mint = &handle_mut(2);
    let step = TransferCheckedStep {
        from: &handle_mut(1),
        mint,
        to: &handle_mut(3),
        authority: mint,
        amount: 1,
        decimals: 0,
    };
    let (accounts, _) = written(&step);
    assert!(accounts[1] == ([2; 32], false, false));
    assert!(accounts[3] == ([2; 32], true, false));
}
