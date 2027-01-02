//! Unit tests for `src/constraints.rs`: what each `token::`, `mint::` and `associated_token::`
//! constraint accepts, rejects and creates. The `associated_token::` check hashes an address, so
//! its tests run on solana only.

use alloc::vec;
use {
    super::*,
    crate::{
        prelude::{
            InterfaceAccount, NaclacAccount, ToUncheckedAccount, ASSOCIATED_TOKEN_PROGRAM_ID,
            SYSTEM_PROGRAM_ID, TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
        },
        test_support::{account, key, mint_data, program, token_account_data, with_extensions},
        token::{Mint, TokenAccount},
    },
    naclac_core::constraint::{
        AccountConstraint, AccountConstraintCreate, AccountConstraintInit, ConstraintCreation,
    },
};

type Outcome = core::result::Result<(), NaclacError>;
type Tokens = InterfaceAccount<TokenAccount>;
type TokenRules = token::Constraint;
type MintRules = mint::Constraint;
type AtaRules = associated_token::Constraint;

fn token_check<A>(account: &A, args: token::Args) -> Outcome
where
    A: ToUncheckedAccount + NaclacAccount + ConstraintTarget<TokenAccount>,
{
    <TokenRules as AccountConstraint<A>>::check(account, &args)
}

fn mint_check(account: &UncheckedAccount, args: mint::Args) -> Outcome {
    <MintRules as AccountConstraint<UncheckedAccount>>::check(account, &args)
}

/// A token account of mint `key(1)` held by `key(2)`, owned by `owner_program`.
fn tokens(owner_program: Address) -> UncheckedAccount {
    account(
        key(8),
        owner_program,
        &token_account_data(key(1), key(2), 5),
    )
}

fn mint_account(address: Address) -> UncheckedAccount {
    account(address, TOKEN_PROGRAM_ID, &mint_data(key(1), 6))
}

fn matching_token_args() -> token::Args {
    token::Args::default()
        .mint(mint_account(key(1)))
        .authority(key(2))
}

#[test]
fn a_token_constraint_accepts_a_matching_account_of_either_token_program() {
    for owner in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
        let args = matching_token_args().token_program(program(owner));
        assert!(token_check(&tokens(owner), args) == Ok(()));
        assert!(token_check(&tokens(owner), matching_token_args()) == Ok(()));
    }
}

#[test]
fn a_token_constraint_accepts_a_loaded_interface_account() {
    let info = tokens(TOKEN_2022_PROGRAM_ID);
    let loaded = Tokens::try_from(&info, 0).unwrap();
    assert!(token_check(&loaded, matching_token_args()) == Ok(()));
}

#[test]
fn every_wrapper_of_a_token_account_or_mint_can_take_its_constraint() {
    fn tokens<A: ConstraintTarget<TokenAccount>>() {}
    fn mints<A: ConstraintTarget<Mint>>() {}
    tokens::<Account<TokenAccount>>();
    tokens::<Tokens>();
    tokens::<Box<Tokens>>();
    tokens::<Signer>();
    tokens::<UncheckedAccount>();
    mints::<Account<Mint>>();
    mints::<InterfaceAccount<Mint>>();
    mints::<Box<InterfaceAccount<Mint>>>();
    mints::<UncheckedAccount>();
    #[cfg(feature = "bytemuck")]
    {
        tokens::<crate::prelude::Loaded<Tokens>>();
        mints::<crate::prelude::Loaded<Account<Mint>>>();
    }
}

#[test]
fn a_token_constraint_rejects_each_mismatch_with_its_own_error() {
    let account = tokens(TOKEN_PROGRAM_ID);
    let other_mint = token::Args::default().mint(mint_account(key(3)));
    assert!(token_check(&account, other_mint) == Err(NaclacError::ConstraintTokenMint));

    let other_authority = token::Args::default().authority(key(3));
    let wrong_authority = Err(NaclacError::ConstraintTokenAuthority);
    assert!(token_check(&account, other_authority) == wrong_authority);

    let newer = program(TOKEN_2022_PROGRAM_ID);
    let other_program = matching_token_args().token_program(newer);
    assert!(token_check(&account, other_program) == Err(NaclacError::ProgramIdMismatch));

    let foreign = tokens(key(3));
    let error = token_check(&foreign, matching_token_args());
    assert!(error == Err(NaclacError::ConstraintOwner));
}

#[test]
fn a_token_constraint_rejects_an_account_of_a_program_that_is_not_a_token_program() {
    let id = key(3);
    let args = token::Args::default().token_program(program(id));
    assert!(token_check(&tokens(id), args) == Err(NaclacError::ConstraintOwner));
}

#[test]
fn a_token_constraint_rejects_a_mint() {
    let legacy = program(TOKEN_PROGRAM_ID);
    let args = token::Args::default().token_program(legacy);
    assert!(token_check(&mint_account(key(9)), args).is_err());
}

#[test]
fn a_token_constraint_rejects_an_uninitialized_account() {
    let mut data = token_account_data(key(1), key(2), 5);
    data[108] = 0;
    let uninitialized = account(key(8), TOKEN_PROGRAM_ID, &data);
    assert!(token_check(&uninitialized, matching_token_args()).is_err());
}

#[test]
fn a_token_constraint_rejects_a_multisig_that_reads_as_a_match() {
    // A 1-of-4 multisig. Its signer addresses, from byte 3, are chosen by its creator, and its
    // first 32 bytes read as a mint address.
    let mut data = vec![0u8; 355];
    data[..3].copy_from_slice(&[1, 4, 1]);
    data[32..64].copy_from_slice(&key(2).to_bytes());
    data[108] = 1;
    let mut start = [0u8; 32];
    start.copy_from_slice(&data[..32]);
    let args = token::Args::default()
        .mint(mint_account(Address::new_from_array(start)))
        .authority(key(2));
    let multisig = account(key(8), TOKEN_PROGRAM_ID, &data);
    assert!(token_check(&multisig, args) == Err(NaclacError::InvalidAccountDiscriminator));
}

#[test]
fn naming_only_the_token_program_still_needs_a_token_account() {
    let legacy = program(TOKEN_PROGRAM_ID);
    let args = token::Args::default().token_program(legacy);
    let short = account(key(8), TOKEN_PROGRAM_ID, &[1]);
    assert!(token_check(&short, args) == Err(NaclacError::InvalidAccountDiscriminator));
}

#[test]
fn a_mint_constraint_accepts_a_matching_mint() {
    let args = mint::Args::default()
        .decimals(6)
        .authority(Some(key(1)))
        .token_program(program(TOKEN_PROGRAM_ID));
    assert!(mint_check(&mint_account(key(9)), args) == Ok(()));
}

#[test]
fn a_mint_constraint_rejects_each_mismatch_with_its_own_error() {
    let mint = mint_account(key(9));
    let decimals = mint::Args::default().decimals(9);
    assert!(mint_check(&mint, decimals) == Err(NaclacError::ConstraintMintDecimals));

    let authority = mint::Args::default().authority(Some(key(3)));
    assert!(mint_check(&mint, authority) == Err(NaclacError::ConstraintMintAuthority));

    let freeze = mint::Args::default().freeze_authority(Some(key(3)));
    assert!(mint_check(&mint, freeze) == Err(NaclacError::ConstraintMintFreezeAuthority));

    let foreign = account(key(9), key(3), &mint_data(key(1), 6));
    let error = mint_check(&foreign, mint::Args::default());
    assert!(error == Err(NaclacError::ConstraintOwner));
}

#[test]
fn a_mint_constraint_can_require_that_nobody_has_an_authority() {
    let nobody = || mint::Args::default().authority(None).freeze_authority(None);
    let mut data = mint_data(key(1), 6);
    let with_authority = account(key(9), TOKEN_PROGRAM_ID, &data);
    let wrong_authority = Err(NaclacError::ConstraintMintAuthority);
    assert!(mint_check(&with_authority, nobody()) == wrong_authority);

    data[0] = 0;
    let fixed = account(key(9), TOKEN_PROGRAM_ID, &data);
    assert!(mint_check(&fixed, nobody()) == Ok(()));

    data[46] = 1;
    let freezable = account(key(9), TOKEN_PROGRAM_ID, &data);
    let wrong_freeze = Err(NaclacError::ConstraintMintFreezeAuthority);
    assert!(mint_check(&freezable, nobody()) == wrong_freeze);
}

#[test]
fn a_token_constraint_checks_who_else_can_spend_from_or_close_the_account() {
    let nobody = || token::Args::default().delegate(None).close_authority(None);
    let mut data = token_account_data(key(1), key(2), 5);
    let plain = account(key(8), TOKEN_PROGRAM_ID, &data);
    assert!(token_check(&plain, nobody()) == Ok(()));

    data[72] = 1;
    data[76..108].copy_from_slice(&key(3).to_bytes());
    let delegated = account(key(8), TOKEN_PROGRAM_ID, &data);
    let wrong_delegate = Err(NaclacError::ConstraintTokenDelegate);
    assert!(token_check(&delegated, nobody()) == wrong_delegate);

    data[129] = 1;
    data[133..165].copy_from_slice(&key(4).to_bytes());
    let both = account(key(8), TOKEN_PROGRAM_ID, &data);
    let args = token::Args::default().delegate(Some(key(3)));
    let wrong_closer = Err(NaclacError::ConstraintTokenCloseAuthority);
    assert!(token_check(&both, args.close_authority(None)) == wrong_closer);
    let args = token::Args::default().delegate(Some(key(3)));
    assert!(token_check(&both, args.close_authority(Some(key(4)))) == Ok(()));
}

#[test]
fn a_mint_constraint_rejects_a_token_account() {
    // Byte 44 of this token account, where a mint keeps its decimals, is part of its owner.
    let args = mint::Args::default().decimals(2);
    assert!(mint_check(&tokens(TOKEN_PROGRAM_ID), args).is_err());
}

#[test]
fn a_mint_constraint_rejects_an_uninitialized_mint() {
    let mut data = mint_data(key(1), 6);
    data[45] = 0;
    let uninitialized = account(key(9), TOKEN_PROGRAM_ID, &data);
    let args = mint::Args::default().decimals(6).authority(Some(key(1)));
    assert!(mint_check(&uninitialized, args).is_err());
}

#[test]
fn a_mint_constraint_rejects_a_multisig_that_reads_as_a_match() {
    // A 1-of-6 multisig whose signer addresses put the decimals at byte 44 and the mint account
    // type at byte 165.
    let mut data = vec![0u8; 355];
    data[..3].copy_from_slice(&[1, 6, 1]);
    data[44] = 6;
    data[165] = 1;
    let multisig = account(key(9), TOKEN_PROGRAM_ID, &data);
    let args = mint::Args::default().decimals(6);
    assert!(mint_check(&multisig, args) == Err(NaclacError::InvalidAccountDiscriminator));
}

#[test]
fn init_allocates_the_base_length_under_the_named_token_program() {
    let space = <TokenRules as AccountConstraintInit<UncheckedAccount>>::space;
    // SAFETY: nothing else refers to the test accounts' data.
    assert!(unsafe { space(&matching_token_args()) } == Ok(165));
    // SAFETY: as above.
    let no_mint = unsafe { space(&token::Args::default()) };
    assert!(no_mint == Err(NaclacError::ConstraintAccountIsNone));
    let space = <MintRules as AccountConstraintInit<UncheckedAccount>>::space;
    // SAFETY: as above.
    assert!(unsafe { space(&mint::Args::default()) } == Ok(82));

    let token_owner = <TokenRules as AccountConstraintInit<UncheckedAccount>>::owner;
    let mint_owner = <MintRules as AccountConstraintInit<UncheckedAccount>>::owner;
    for id in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
        let args = token::Args::default().token_program(program(id));
        assert!(token_owner(&args) == Ok(id));
        let args = mint::Args::default().token_program(program(id));
        assert!(mint_owner(&args) == Ok(id));
    }
    let mismatch = Err(NaclacError::ProgramIdMismatch);
    let args = token::Args::default().token_program(program(key(3)));
    assert!(token_owner(&args) == mismatch);
    assert!(token_owner(&token::Args::default()) == mismatch);
    let args = mint::Args::default().token_program(program(key(3)));
    assert!(mint_owner(&args) == mismatch);
    assert!(mint_owner(&mint::Args::default()) == mismatch);
}

#[test]
fn init_sizes_a_token_account_while_its_mint_is_held_for_writing() {
    let base = mint_data(key(1), 6);
    let data = with_extensions(base, 1, &[(1, &[0u8; 108])]);
    let mint = account(key(1), TOKEN_2022_PROGRAM_ID, &data);
    let _held = InterfaceAccount::<Mint>::try_from_mut(&mint, 0).unwrap();
    let args = token::Args::default().mint(mint);
    let space = <TokenRules as AccountConstraintInit<UncheckedAccount>>::space;
    // SAFETY: the wrapper holds the mint but no reference into its data is live.
    assert!(unsafe { space(&args) } == Ok(178));
}

#[test]
fn init_needs_every_value_the_instruction_takes() {
    let initialize = <TokenRules as AccountConstraintInit<UncheckedAccount>>::initialize;
    let account = account(key(8), TOKEN_PROGRAM_ID, &[0u8; 165]);
    let legacy = program(TOKEN_PROGRAM_ID);
    let args = matching_token_args().token_program(legacy);
    assert!(initialize(&account, 2, &args, &[]) == Ok(()));
    let missing = Err(NaclacError::ConstraintAccountIsNone.err(2));
    assert!(initialize(&account, 2, &matching_token_args(), &[]) == missing);

    let initialize = <MintRules as AccountConstraintInit<UncheckedAccount>>::initialize;
    let args = mint::Args::default()
        .decimals(6)
        .authority(Some(key(1)))
        .token_program(legacy);
    assert!(initialize(&account, 2, &args, &[]) == Ok(()));
    for authority in [Some(key(1)), None] {
        let args = mint::Args::default().decimals(6).authority(authority);
        assert!(initialize(&account, 2, &args, &[]) == missing);
    }
    let nobody = mint::Args::default()
        .decimals(6)
        .authority(None)
        .token_program(legacy);
    assert!(initialize(&account, 2, &nobody, &[]) == missing);
}

fn creation(idempotent: bool) -> ConstraintCreation<'static> {
    ConstraintCreation {
        account: account(key(8), SYSTEM_PROGRAM_ID, &[]),
        index: 2,
        payer: account(key(7), SYSTEM_PROGRAM_ID, &[]),
        system_program: program(SYSTEM_PROGRAM_ID),
        idempotent,
        extra_accounts: None,
        payer_signer_seeds: &[],
    }
}

fn ata_args(token_program: Address, ata_program: Address) -> associated_token::Args {
    associated_token::Args::default()
        .mint(mint_account(key(1)))
        .authority(account(key(2), SYSTEM_PROGRAM_ID, &[]))
        .token_program(program(token_program))
        .associated_token_program(program(ata_program))
}

#[test]
fn an_associated_token_account_is_created_only_by_the_right_programs() {
    let create = <AtaRules as AccountConstraintCreate<UncheckedAccount>>::create;
    for idempotent in [false, true] {
        let args = ata_args(TOKEN_PROGRAM_ID, ASSOCIATED_TOKEN_PROGRAM_ID);
        assert!(create(&args, creation(idempotent)) == Ok(()));
    }
    let mismatch = Err(NaclacError::ProgramIdMismatch.err(2));
    let args = ata_args(key(3), ASSOCIATED_TOKEN_PROGRAM_ID);
    assert!(create(&args, creation(false)) == mismatch);
    let args = ata_args(TOKEN_PROGRAM_ID, key(3));
    assert!(create(&args, creation(false)) == mismatch);
    let missing = Err(NaclacError::ConstraintAccountIsNone.err(2));
    assert!(create(&associated_token::Args::default(), creation(false)) == missing);
}

#[cfg(not(feature = "pinocchio"))]
mod associated_token_check {
    use {
        super::*, crate::associated_token::find_associated_token_bump,
        spl_associated_token_account::instruction::create_associated_token_account as create_ata,
    };

    /// The official associated token address of wallet `key(2)` for mint `key(1)`.
    fn official_address(token_program: Address) -> Address {
        let instruction = create_ata(&key(7), &key(2), &key(1), &token_program);
        instruction.accounts[1].pubkey
    }

    fn check(address: Address, owner_program: Address, args: associated_token::Args) -> Outcome {
        let data = token_account_data(key(1), key(2), 5);
        let account = account(address, owner_program, &data);
        <AtaRules as AccountConstraint<UncheckedAccount>>::check(&account, &args)
    }

    fn args(token_program: Address) -> associated_token::Args {
        ata_args(token_program, ASSOCIATED_TOKEN_PROGRAM_ID)
    }

    #[test]
    fn the_official_address_is_accepted_with_and_without_a_bump() {
        for id in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
            let address = official_address(id);
            assert!(check(address, id, args(id)) == Ok(()));
            let Some(bump) = find_associated_token_bump(&address, &key(2), &id, &key(1)) else {
                panic!("no bump derives the official address");
            };
            assert!(check(address, id, args(id).bump(bump)) == Ok(()));
            let lower = args(id).bump(bump.wrapping_sub(1));
            assert!(check(address, id, lower) == Err(NaclacError::ConstraintSeeds));
        }
    }

    #[test]
    fn each_mismatch_has_its_own_error() {
        let id = TOKEN_PROGRAM_ID;
        let address = official_address(id);
        let wrong_address = check(key(9), id, args(id));
        assert!(wrong_address == Err(NaclacError::ConstraintSeeds));
        let wrong_owner = check(address, TOKEN_2022_PROGRAM_ID, args(id));
        assert!(wrong_owner == Err(NaclacError::ConstraintOwner));
        let wrong_mint = check(address, id, args(id).mint(mint_account(key(3))));
        assert!(wrong_mint == Err(NaclacError::ConstraintTokenMint));
        let other = account(key(3), SYSTEM_PROGRAM_ID, &[]);
        let wrong_authority = check(address, id, args(id).authority(other));
        assert!(wrong_authority == Err(NaclacError::ConstraintTokenAuthority));
        let missing = check(address, id, associated_token::Args::default());
        assert!(missing == Err(NaclacError::ConstraintAccountIsNone));
    }
}
