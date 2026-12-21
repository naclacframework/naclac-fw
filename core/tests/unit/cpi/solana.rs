//! Unit tests for `src/cpi/solana.rs`.

use {
    super::*,
    crate::prelude::{Address, CpiHandle, ProgramError, UncheckedAccount, UncheckedAccountData},
    alloc::{boxed::Box, rc::Rc, vec},
    core::{cell::RefCell, marker::PhantomData},
    solana_instruction::{AccountMeta, Instruction},
};

fn handle(key: u8) -> CpiHandle<'static> {
    let data: &'static mut [u8] = Box::leak(Box::new([0u8; 4]));
    CpiHandle {
        info: UncheckedAccount::from_data(Box::leak(Box::new(UncheckedAccountData {
            key: Box::leak(Box::new(Address::new_from_array([key; 32]))),
            lamports: Rc::new(RefCell::new(Box::leak(Box::new(1u64)))),
            data: Rc::new(RefCell::new(data)),
            owner: Box::leak(Box::new(Address::new_from_array([0xAA; 32]))),
            _unused: 0,
            is_signer: false,
            is_writable: true,
            executable: false,
        }))),
        _phantom: PhantomData,
    }
}

fn account(handle: CpiHandle<'static>, is_writable: bool) -> CpiAccount<'static> {
    CpiAccount {
        handle,
        is_signer: false,
        is_writable,
    }
}

fn by_invoke_signed(
    program: CpiHandle<'static>,
    accounts: &[CpiAccount<'static>; 2],
) -> crate::prelude::Result<()> {
    let instruction = Instruction {
        program_id: *program.info.key,
        accounts: accounts
            .iter()
            .map(|account| AccountMeta {
                pubkey: *account.handle.info.key,
                is_signer: account.is_signer,
                is_writable: account.is_writable,
            })
            .collect(),
        data: vec![1, 2, 3],
    };
    invoke_signed(
        &instruction,
        &[accounts[0].handle, accounts[1].handle, program],
        &[],
    )
}

#[test]
fn the_borrow_checks_are_the_ones_invoke_signed_makes() {
    let (program, from, to) = (handle(0xEE), handle(1), handle(2));
    let accounts = [account(from, true), account(to, false)];
    let check = || {
        let paired = invoke_signed_paired(program, &accounts, &[1, 2, 3], &[]);
        assert!(paired == by_invoke_signed(program, &accounts));
        paired
    };

    assert!(check() == Ok(()));
    {
        let _shared = from.info.data.borrow();
        assert!(check().is_err());
    }
    {
        let _exclusive = from.info.lamports.borrow_mut();
        assert!(check().is_err());
    }
    {
        let _exclusive = to.info.lamports.borrow_mut();
        assert!(check() == Ok(()));
    }
    {
        let _shared = to.info.data.borrow();
        assert!(check() == Ok(()));
    }
    {
        let _exclusive = program.info.data.borrow_mut();
        assert!(check() == Ok(()));
    }
}

#[test]
fn the_account_reference_counts_are_unchanged() {
    let (program, from) = (handle(0xEE), handle(1));
    let counts = || {
        (
            Rc::strong_count(&from.info.lamports),
            Rc::strong_count(&from.info.data),
            Rc::strong_count(&program.info.data),
        )
    };
    let before = counts();
    assert!(invoke_signed_paired(program, &[account(from, true)], &[], &[]) == Ok(()));
    assert!(counts() == before);
}

#[test]
fn no_accounts_is_allowed() {
    let program = handle(0xEE);
    assert!(invoke_signed_paired(program, &[], &[7], &[]) == Ok(()));
}

#[test]
fn a_built_in_program_needs_no_account_of_its_own() {
    let (from, to) = (handle(1), handle(2));
    let accounts = [account(from, true), account(to, false)];
    let program_id = *handle(0xEE).info.key;
    assert!(invoke_signed_builtin_slice(program_id, &accounts, &[], &[]) == Ok(()));
    let _shared = from.info.data.borrow();
    assert!(invoke_signed_builtin_slice(program_id, &accounts, &[], &[]).is_err());
}

#[test]
fn the_maximum_is_accepted_and_one_more_is_rejected() {
    let program = handle(0xEE);
    let accounts = [account(handle(1), true); MAX_PAIRED_ACCOUNTS + 1];
    assert!(
        invoke_signed_paired_slice(program, &accounts[..MAX_PAIRED_ACCOUNTS], &[], &[]) == Ok(())
    );
    assert!(
        invoke_signed_paired_slice(program, &accounts, &[], &[])
            == Err(ProgramError::InvalidArgument)
    );
}
