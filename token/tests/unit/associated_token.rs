//! Unit tests for `src/associated_token.rs`: the methods' program checks, the CPI variants behind
//! them, and on solana the address derivation against the official instruction builder.

use {
    super::*,
    crate::{
        prelude::{
            NaclacAccount, UncheckedAccount, ASSOCIATED_TOKEN_PROGRAM_ID, SYSTEM_PROGRAM_ID,
            TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, program},
        wrappers::{AssociatedToken, Program},
    },
};

#[cfg(not(feature = "pinocchio"))]
use spl_associated_token_account::instruction::create_associated_token_account as create_ata;

type Call = fn(CpiHandle<'static>, AtaCpiAccounts<'static>) -> Result<()>;

fn calls() -> [Call; 5] {
    [
        create as Call,
        |p, a| create_signed(p, a, &[]),
        create_idempotent as Call,
        |p, a| create_idempotent_signed(p, a, &[]),
        |p, a| create_idempotent_with_extra_accounts_signed(p, a, &[], &[]),
    ]
}

fn readonly(address: Address) -> CpiHandle<'static> {
    CpiHandle::new(account(address, SYSTEM_PROGRAM_ID, &[]))
}

fn writable(address: Address) -> CpiHandleMut<'static> {
    CpiHandleMut::new(account(address, SYSTEM_PROGRAM_ID, &[]))
}

fn accounts(token_program: Address) -> AtaCpiAccounts<'static> {
    AtaCpiAccounts {
        payer: writable(key(1)),
        associated_token: writable(key(2)),
        authority: readonly(key(3)),
        mint: readonly(key(4)),
        system_program: CpiHandle::new(program(SYSTEM_PROGRAM_ID)),
        token_program: CpiHandle::new(program(token_program)),
    }
}

fn ata_program(address: Address) -> CpiHandle<'static> {
    CpiHandle::new(program(address))
}

fn ata_program_account() -> Program<AssociatedToken> {
    let info = program(ASSOCIATED_TOKEN_PROGRAM_ID);
    let Ok(ata) = <Program<AssociatedToken> as NaclacAccount>::try_from(&info, 0) else {
        panic!("the associated token program loads");
    };
    ata
}

#[test]
fn every_variant_runs_with_either_token_program() {
    for call in calls() {
        for token_program in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
            let program = ata_program(ASSOCIATED_TOKEN_PROGRAM_ID);
            assert!(call(program, accounts(token_program)) == Ok(()));
        }
    }
}

#[test]
fn every_method_rejects_a_wrong_system_or_token_program() {
    let ata = ata_program_account();
    let mut payer: UncheckedAccount = account(key(1), SYSTEM_PROGRAM_ID, &[]);
    let mut associated_token = account(key(2), SYSTEM_PROGRAM_ID, &[]);
    let authority = account(key(3), SYSTEM_PROGRAM_ID, &[]);
    let mint = account(key(4), TOKEN_PROGRAM_ID, &[]);
    let wrong = key(9);
    let refused: Result<()> = Err(NaclacError::ProgramIdMismatch.into());

    for (system_id, token_id) in [(wrong, TOKEN_PROGRAM_ID), (SYSTEM_PROGRAM_ID, wrong)] {
        let system_program = program(system_id);
        let token_program = program(token_id);

        macro_rules! accounts {
            () => {
                CreateAtaAccounts {
                    payer: &mut payer,
                    associated_token: &mut associated_token,
                    authority: &authority,
                    mint: &mint,
                    system_program: &system_program,
                    token_program: &token_program,
                }
            };
        }
        assert!(ata.create(accounts!()) == refused);
        assert!(ata.create_signed(accounts!(), &[]) == refused);
        assert!(ata.create_idempotent(accounts!()) == refused);
        assert!(ata.create_idempotent_signed(accounts!(), &[]) == refused);
        assert!(
            ata.create_idempotent_with_extra_accounts_signed(accounts!(), &[], &[]) == refused
        );
    }
}

#[test]
fn extra_accounts_are_taken_up_to_the_limit() {
    let extras: [CpiHandle<'static>; MAX_ATA_CREATE_EXTRA_ACCOUNTS + 1] =
        core::array::from_fn(|i| readonly(key(20 + i as u8)));
    let call = |count: usize| {
        create_idempotent_with_extra_accounts_signed(
            ata_program(ASSOCIATED_TOKEN_PROGRAM_ID),
            accounts(TOKEN_PROGRAM_ID),
            &extras[..count],
            &[],
        )
    };
    for count in 0..=MAX_ATA_CREATE_EXTRA_ACCOUNTS {
        assert!(call(count) == Ok(()));
    }
    let too_many = call(MAX_ATA_CREATE_EXTRA_ACCOUNTS + 1);
    assert!(too_many == Err(NaclacError::TooManyExtraAccounts.into()));
}

#[test]
fn the_program_wrapper_methods_run() {
    let ata = ata_program_account();
    let mut payer: UncheckedAccount = account(key(1), SYSTEM_PROGRAM_ID, &[]);
    let mut associated_token = account(key(2), SYSTEM_PROGRAM_ID, &[]);
    let authority = account(key(3), SYSTEM_PROGRAM_ID, &[]);
    let mint = account(key(4), TOKEN_PROGRAM_ID, &[]);
    let system_program = program(SYSTEM_PROGRAM_ID);
    let token_program = program(TOKEN_PROGRAM_ID);

    macro_rules! accounts {
        () => {
            CreateAtaAccounts {
                payer: &mut payer,
                associated_token: &mut associated_token,
                authority: &authority,
                mint: &mint,
                system_program: &system_program,
                token_program: &token_program,
            }
        };
    }
    assert!(ata.create(accounts!()) == Ok(()));
    assert!(ata.create_signed(accounts!(), &[]) == Ok(()));
    assert!(ata.create_idempotent(accounts!()) == Ok(()));
    assert!(ata.create_idempotent_signed(accounts!(), &[]) == Ok(()));
    assert!(
        ata.create_idempotent_with_extra_accounts_signed(accounts!(), &[], &[]) == Ok(())
    );
}

#[cfg(not(feature = "pinocchio"))]
#[test]
fn the_derived_address_is_the_one_the_official_instruction_names() {
    let (wallet, mint) = (key(3), key(4));
    for token_program in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
        let instruction = create_ata(&key(1), &wallet, &mint, &token_program);
        let expected = instruction.accounts[1].pubkey;
        let Some(bump) = find_associated_token_bump(&expected, &wallet, &token_program, &mint)
        else {
            panic!("no bump derives the official address");
        };
        assert!(derive_ata_address(&wallet, &token_program, &mint, bump) == expected);
        let check = |actual: &Address, mint: &Address, bump: u8| {
            check_associated_token_address(actual, &wallet, &token_program, mint, bump)
        };
        assert!(check(&expected, &mint, bump) == Ok(()));
        let mismatch = Err(NaclacError::ConstraintSeeds);
        assert!(check(&expected, &mint, bump.wrapping_sub(1)) == mismatch);
        assert!(check(&expected, &key(5), bump) == mismatch);
        assert!(check(&key(6), &mint, bump) == mismatch);
        assert!(find_associated_token_bump(&key(6), &wallet, &token_program, &mint).is_none());
    }
}
