//! The Token-2022 extension keys of `mint` and `token` against the real program: what the official
//! reader finds in the accounts they create, what they accept on existing ones, and what a
//! program's own metadata reader sees. Also the keys that check who has a right over an account.

use {
    naclac_client::*,
    spl_token_2022_interface::{
        extension::{
            BaseState, BaseStateWithExtensions, ExtensionType, StateWithExtensions,
            StateWithExtensionsMut,
        },
        state,
    },
    spl_token_metadata_interface::state::TokenMetadata,
    token_borsh_client::{
        get_mint_authority_pda,
        instructions::{
            build_add_metadata_field, build_check_extended_mint, build_check_fixed_owner_account,
            build_check_member_mints, build_check_rights, build_check_with_own_errors,
            build_create_extended_mint, build_create_fixed_owner_account, build_create_member_mint,
            build_create_or_check_mint, build_create_unchecked, build_create_unchecked_extended,
            build_init_mint_authority, AddMetadataFieldAccounts, CheckExtendedMintAccounts,
            CheckFixedOwnerAccountAccounts, CheckMemberMintsAccounts, CheckRightsAccounts,
            CheckWithOwnErrorsAccounts, CreateExtendedMintAccounts, CreateFixedOwnerAccountAccounts,
            CreateMemberMintAccounts, CreateOrCheckMintAccounts, CreateUncheckedAccounts,
            CreateUncheckedExtendedAccounts, InitMintAuthorityAccounts,
        },
        types::{AddMetadataFieldArgs, CreateExtendedMintArgs, PROGRAM_ID},
    },
};

const PROGRAM: &str = "__NAME__";

/// The system program's error for creating an account at an address that is taken.
const SYSTEM_ACCOUNT_ALREADY_IN_USE: u32 = 0;

/// `CpiDataTooLarge`, which names no account.
const CPI_DATA_TOO_LARGE: u32 = 10_043;

/// `ConstraintTokenExtension` for the account at `index`.
const fn mismatch_at(index: u32) -> u32 {
    10_000 + index * 100 + 44
}

/// The mint is account 1 and the token account is account 2, in `check_rights` and in
/// `check_with_own_errors`.
const WRONG_MINT_AUTHORITY: u32 = 10_138;
const WRONG_FREEZE_AUTHORITY: u32 = 10_139;
const WRONG_TOKEN_AUTHORITY: u32 = 10_236;
const WRONG_DELEGATE: u32 = 10_245;
const WRONG_CLOSE_AUTHORITY: u32 = 10_246;

/// The program's own errors, in the order of `TokenSuiteError`.
const OWN_WRONG_DECIMALS: u32 = 6000;
const OWN_WRONG_MINT_AUTHORITY: u32 = 6001;
const OWN_CLOSABLE_MINT: u32 = 6002;
const OWN_WRONG_MINT: u32 = 6003;
const OWN_DELEGATED_ACCOUNT: u32 = 6004;

type Outcome = Result<NaclacTransactionMetadata, NaclacClientError>;

fn assert_custom_code(outcome: Outcome, expected: u32) {
    match outcome {
        Err(NaclacClientError::TransactionFailed {
            instruction_err: InstructionError::Custom(code),
            ..
        }) => assert_eq!(code, expected, "wrong custom error code"),
        other => panic!("expected a Custom({expected}) transaction failure, got {other:?}"),
    }
}

fn mint_address(id: u64) -> Address {
    Address::find_program_address(&[b"mint", &id.to_le_bytes()], &PROGRAM_ID).0
}

struct Fixture {
    provider: NaclacProvider,
    payer: Address,
    mint_authority: Address,
}

impl Fixture {
    fn new() -> Self {
        let payer = load_node_wallet().expect("Failed to load local Solana keypair");
        let provider =
            NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
        let payer = provider.payer.address();
        let (mint_authority, _) = get_mint_authority_pda(&PROGRAM_ID);
        build_init_mint_authority(
            &provider,
            PROGRAM_ID,
            InitMintAuthorityAccounts {
                payer,
                mint_authority,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
        .expect("init_mint_authority should succeed");
        Fixture {
            provider,
            payer,
            mint_authority,
        }
    }

    fn create_extended(&self, id: u64, name: &str, uri: &str, token_program: Address) -> Outcome {
        build_create_extended_mint(
            &self.provider,
            PROGRAM_ID,
            CreateExtendedMintArgs {
                id,
                name: name.to_string(),
                uri: uri.to_string(),
            },
            CreateExtendedMintAccounts {
                payer: self.payer,
                mint: mint_address(id),
                mint_authority: self.mint_authority,
                token_program,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
    }

    fn create_member(&self, id: u64, group_mint: Address) -> Outcome {
        build_create_member_mint(
            &self.provider,
            PROGRAM_ID,
            id,
            CreateMemberMintAccounts {
                payer: self.payer,
                group_mint,
                mint: mint_address(id),
                mint_authority: self.mint_authority,
                token_program: TOKEN_2022_PROGRAM_ID,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
    }

    /// The mints of an extended mint and of a member of its group.
    fn extended_and_member(&self) -> (Address, Address) {
        self.create_extended(1, "Group", "uri", TOKEN_2022_PROGRAM_ID)
            .expect("the extended mint should be created");
        let (group_mint, member) = (mint_address(1), mint_address(2));
        self.create_member(2, group_mint)
            .expect("the member mint should be created");
        (group_mint, member)
    }

    fn create_fixed_owner(&self, mint: Address) -> Address {
        let seeds = [&b"fixed_owner"[..], mint.as_ref()];
        let (token_account, _) = Address::find_program_address(&seeds, &PROGRAM_ID);
        build_create_fixed_owner_account(
            &self.provider,
            PROGRAM_ID,
            CreateFixedOwnerAccountAccounts {
                payer: self.payer,
                mint,
                token_account,
                token_program: TOKEN_2022_PROGRAM_ID,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
        .expect("the token account should be created");
        token_account
    }

    fn check_fixed_owner(&self, token_account: Address) -> Outcome {
        build_check_fixed_owner_account(
            &self.provider,
            PROGRAM_ID,
            CheckFixedOwnerAccountAccounts { token_account },
        )
        .send_and_confirm()
    }

    fn create_unchecked(&self, id: u64, token_program: Address) -> Outcome {
        build_create_unchecked(
            &self.provider,
            PROGRAM_ID,
            id,
            CreateUncheckedAccounts {
                payer: self.payer,
                mint: mint_address(id),
                token_account: unchecked_token_address(id),
                token_program,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
    }

    fn create_unchecked_extended(&self, id: u64) -> Outcome {
        build_create_unchecked_extended(
            &self.provider,
            PROGRAM_ID,
            id,
            CreateUncheckedExtendedAccounts {
                payer: self.payer,
                mint: mint_address(id),
                token_account: unchecked_token_address(id),
                token_program: TOKEN_2022_PROGRAM_ID,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
    }

    fn check_with_own_errors(&self, mint: Address, token_account: Address) -> Outcome {
        self.provider
            .expire_blockhash()
            .expect("the blockhash should expire");
        build_check_with_own_errors(
            &self.provider,
            PROGRAM_ID,
            CheckWithOwnErrorsAccounts {
                authority: self.payer,
                mint,
                token_account,
            },
        )
        .send_and_confirm()
    }

    fn edit_mint(&self, address: &Address, edit: impl FnOnce(&mut state::Mint)) {
        let account = self.provider.get_account(address);
        let account = account.expect("the mint should exist");
        let mut data = account.data;
        let mut mint = StateWithExtensionsMut::<state::Mint>::unpack(&mut data)
            .expect("the official reader should accept the mint");
        edit(&mut mint.base);
        mint.pack_base();
        self.provider
            .set_account(address, data, &account.owner, account.lamports)
            .expect("the mint should be replaced");
    }

    fn edit_token_account(&self, address: &Address, edit: impl FnOnce(&mut state::Account)) {
        let account = self.provider.get_account(address);
        let account = account.expect("the token account should exist");
        let mut data = account.data;
        let mut tokens = StateWithExtensionsMut::<state::Account>::unpack(&mut data)
            .expect("the official reader should accept the token account");
        edit(&mut tokens.base);
        tokens.pack_base();
        self.provider
            .set_account(address, data, &account.owner, account.lamports)
            .expect("the token account should be replaced");
    }

    /// The account's data, once its lamports are found to be exactly its rent.
    fn rent_paid_data(&self, address: &Address) -> Vec<u8> {
        let account = self.provider.get_account(address);
        let account = account.expect("the account should exist");
        let rent = self
            .provider
            .get_minimum_balance_for_rent_exemption(account.data.len())
            .expect("the rent should be known");
        assert_eq!(account.lamports, rent);
        account.data
    }
}

/// The account's extensions, in the order of their type numbers.
fn extension_types<S: BaseState>(
    account: &impl BaseStateWithExtensions<S>,
) -> Vec<ExtensionType> {
    let mut found = account
        .get_extension_types()
        .expect("the official reader should list the extensions");
    found.sort_by_key(|extension| u16::from(*extension));
    found
}

fn metadata_of(mint: &StateWithExtensions<state::Mint>) -> TokenMetadata {
    mint.get_variable_len_extension::<TokenMetadata>()
        .expect("the official reader should read the metadata")
}

/// The calls the program itself made to Token-2022.
fn token_calls(result: &NaclacTransactionMetadata) -> usize {
    let calls = result.inner_instructions.as_ref();
    let calls = calls.expect("litesvm reports the inner instructions").iter();
    calls
        .filter(|call| call.stack_height == 2 && call.program_id == TOKEN_2022_PROGRAM_ID)
        .count()
}

#[test]
fn a_mint_gets_the_extensions_written_on_it() {
    let fixture = Fixture::new();
    let longest = ("n".repeat(32), "u".repeat(200));
    let short = ("Extended".to_string(), "https://example.invalid/e.json".to_string());
    for (id, (name, uri)) in [(1, short), (2, longest)] {
        let result = fixture
            .create_extended(id, &name, &uri, TOKEN_2022_PROGRAM_ID)
            .expect("the extended mint should be created");
        println!("{PROGRAM}: {} CU for an extended mint", result.compute_units_consumed);
        if PROGRAM != "token_wincode" {
            assert_eq!(token_calls(&result), 1);
        }

        let address = mint_address(id);
        let data = fixture.rent_paid_data(&address);
        let mint = StateWithExtensions::<state::Mint>::unpack(&data);
        let mint = mint.expect("the official reader should accept the mint");
        assert_eq!(mint.base.decimals, 6);
        assert_eq!(mint.base.supply, 0);
        assert_eq!(
            extension_types(&mint),
            [
                ExtensionType::TransferFeeConfig,
                ExtensionType::MintCloseAuthority,
                ExtensionType::DefaultAccountState,
                ExtensionType::NonTransferable,
                ExtensionType::PermanentDelegate,
                ExtensionType::TransferHook,
                ExtensionType::MetadataPointer,
                ExtensionType::TokenMetadata,
                ExtensionType::GroupPointer,
                ExtensionType::TokenGroup,
                ExtensionType::ScaledUiAmount,
                ExtensionType::Pausable,
                ExtensionType::PermissionedBurn,
            ]
        );
        let metadata = metadata_of(&mint);
        assert_eq!(metadata.name, name);
        assert_eq!(metadata.symbol, "EXT");
        assert_eq!(metadata.uri, uri);
        assert_eq!(
            Option::<Address>::from(metadata.update_authority),
            Some(fixture.payer)
        );
    }
}

#[test]
fn metadata_text_over_235_bytes_is_refused() {
    let fixture = Fixture::new();
    // The symbol takes three more bytes.
    let (name, uri) = ("n".repeat(33), "u".repeat(200));
    let outcome = fixture.create_extended(1, &name, &uri, TOKEN_2022_PROGRAM_ID);
    assert_custom_code(outcome, CPI_DATA_TOO_LARGE);
    assert!(fixture.provider.get_account(&mint_address(1)).is_err());
}

#[test]
fn only_token_2022_creates_a_mint_with_extensions() {
    let fixture = Fixture::new();
    let outcome = fixture.create_extended(1, "name", "uri", TOKEN_PROGRAM_ID);
    assert!(outcome.is_err(), "{outcome:?}");
    assert!(fixture.provider.get_account(&mint_address(1)).is_err());
}

#[test]
fn a_member_mint_joins_its_group_and_its_metadata_is_permanent() {
    let fixture = Fixture::new();
    let (_, member) = fixture.extended_and_member();
    let data = fixture.rent_paid_data(&member);
    let mint = StateWithExtensions::<state::Mint>::unpack(&data);
    let mint = mint.expect("the official reader should accept the mint");
    assert_eq!(
        extension_types(&mint),
        [
            ExtensionType::InterestBearingConfig,
            ExtensionType::MetadataPointer,
            ExtensionType::TokenMetadata,
            ExtensionType::GroupMemberPointer,
            ExtensionType::TokenGroupMember,
        ]
    );
    let metadata = metadata_of(&mint);
    assert_eq!(metadata.name, "Member");
    assert_eq!(Option::<Address>::from(metadata.update_authority), None);
}

#[test]
fn an_existing_mint_must_match_every_key() {
    let fixture = Fixture::new();
    let (extended, member) = fixture.extended_and_member();
    let check = |mint: Address, authority: Address| {
        build_check_extended_mint(
            &fixture.provider,
            PROGRAM_ID,
            CheckExtendedMintAccounts { authority, mint },
        )
        .send_and_confirm()
    };
    check(extended, fixture.payer).expect("the mint matches the keys it was created with");
    assert_custom_code(check(extended, fixture.mint_authority), mismatch_at(1));
    assert_custom_code(check(member, fixture.payer), mismatch_at(1));
}

#[test]
fn each_mint_of_a_list_is_checked() {
    let fixture = Fixture::new();
    let (extended, member) = fixture.extended_and_member();
    let check = |rate_authority: Address, mints: &[Address]| {
        let item = |address: &Address| AccountMeta {
            address: *address,
            is_signer: false,
            is_writable: false,
        };
        build_check_member_mints(
            &fixture.provider,
            PROGRAM_ID,
            CheckMemberMintsAccounts {
                rate_authority,
                mints: mints.iter().map(item).collect(),
            },
        )
        .send_and_confirm()
    };
    check(fixture.payer, &[member]).expect("the mint has only allowed extensions");
    let wrong_authority = check(fixture.mint_authority, &[member]);
    assert_custom_code(wrong_authority, mismatch_at(1));
    assert_custom_code(check(fixture.payer, &[member, extended]), mismatch_at(2));
}

#[test]
fn an_existing_mint_is_checked_instead_of_created() {
    let fixture = Fixture::new();
    let call = |close_authority: Address| {
        build_create_or_check_mint(
            &fixture.provider,
            PROGRAM_ID,
            7,
            CreateOrCheckMintAccounts {
                payer: fixture.payer,
                close_authority,
                mint: mint_address(7),
                token_program: TOKEN_2022_PROGRAM_ID,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
    };
    let close_authority = Keypair::new().address();
    call(close_authority).expect("the first call creates the mint");
    let data = fixture.rent_paid_data(&mint_address(7));
    fixture
        .provider
        .expire_blockhash()
        .expect("the blockhash should expire");
    call(close_authority).expect("the second call accepts it");
    assert_eq!(fixture.rent_paid_data(&mint_address(7)), data);
    let other = call(Keypair::new().address());
    assert_custom_code(other, mismatch_at(2));
}

#[test]
fn a_token_account_with_a_fixed_owner_is_told_from_others() {
    let fixture = Fixture::new();
    let (extended, member) = fixture.extended_and_member();
    for (mint, expected) in [
        (member, &[ExtensionType::ImmutableOwner][..]),
        (
            extended,
            &[
                ExtensionType::TransferFeeAmount,
                ExtensionType::ImmutableOwner,
                ExtensionType::NonTransferableAccount,
                ExtensionType::TransferHookAccount,
                ExtensionType::PausableAccount,
            ][..],
        ),
    ] {
        let token_account = fixture.create_fixed_owner(mint);
        let data = fixture.rent_paid_data(&token_account);
        let account = StateWithExtensions::<state::Account>::unpack(&data);
        let account = account.expect("the official reader should accept the token account");
        assert_eq!(extension_types(&account), expected);
        fixture
            .check_fixed_owner(token_account)
            .expect("its owner is fixed");
    }

    let plain = Keypair::new();
    naclac_client::utils::create_token_account_with_program(
        &fixture.provider,
        &plain,
        &member,
        &fixture.payer,
        &TOKEN_2022_PROGRAM_ID,
    )
    .expect("the plain token account should be created");
    assert_custom_code(fixture.check_fixed_owner(plain.address()), mismatch_at(0));
}

#[test]
fn a_program_reads_the_metadata_it_has_just_grown() {
    let fixture = Fixture::new();
    fixture
        .create_extended(1, "Group", "uri", TOKEN_2022_PROGRAM_ID)
        .expect("the extended mint should be created");
    let mint = mint_address(1);
    transfer_sol(&fixture.provider, &mint, 10_000_000).expect("the transfer should pass");
    build_add_metadata_field(
        &fixture.provider,
        PROGRAM_ID,
        AddMetadataFieldArgs {
            name: "Group".to_string(),
            key: "level".to_string(),
            value: "7".to_string(),
        },
        AddMetadataFieldAccounts {
            update_authority: fixture.payer,
            mint,
            token_program: TOKEN_2022_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("the program should read what it added");

    let account = fixture.provider.get_account(&mint);
    let data = account.expect("the account should exist").data;
    let state = StateWithExtensions::<state::Mint>::unpack(&data);
    let state = state.expect("the official reader should accept the mint");
    assert_eq!(
        metadata_of(&state).additional_metadata,
        [("level".to_string(), "7".to_string())]
    );
}

fn unchecked_token_address(id: u64) -> Address {
    let seeds = [&b"unchecked_token"[..], &id.to_le_bytes()];
    Address::find_program_address(&seeds, &PROGRAM_ID).0
}

#[test]
fn init_unchecked_creates_a_mint_and_a_token_account() {
    let fixture = Fixture::new();
    for (id, token_program) in [(1, TOKEN_PROGRAM_ID), (2, TOKEN_2022_PROGRAM_ID)] {
        let create = || fixture.create_unchecked(id, token_program);
        create().expect("both accounts should be created");
        let (mint, token_account) = (mint_address(id), unchecked_token_address(id));
        for address in [mint, token_account] {
            let account = fixture.provider.get_account(&address);
            assert_eq!(account.expect("it should exist").owner, token_program);
        }

        let data = fixture.rent_paid_data(&mint);
        let state = StateWithExtensions::<state::Mint>::unpack(&data);
        let state = state.expect("the official reader should accept the mint");
        assert_eq!(state.base.decimals, 6);
        assert!(extension_types(&state).is_empty());
        let data = fixture.rent_paid_data(&token_account);
        let state = StateWithExtensions::<state::Account>::unpack(&data);
        let state = state.expect("the official reader should accept the token account");
        assert_eq!(state.base.mint, mint);
        assert_eq!(state.base.owner, fixture.payer);

        fixture
            .provider
            .expire_blockhash()
            .expect("the blockhash should expire");
        assert!(create().is_err(), "existing accounts are never created again");
    }
}

#[test]
fn a_right_nobody_may_have_is_checked() {
    let fixture = Fixture::new();
    let (closer, other) = (Keypair::new().address(), Keypair::new().address());
    for (id, token_program) in [(1, TOKEN_PROGRAM_ID), (2, TOKEN_2022_PROGRAM_ID)] {
        fixture
            .create_unchecked(id, token_program)
            .expect("both accounts should be created");
        let (mint, token_account) = (mint_address(id), unchecked_token_address(id));
        let check = || {
            fixture
                .provider
                .expire_blockhash()
                .expect("the blockhash should expire");
            build_check_rights(
                &fixture.provider,
                PROGRAM_ID,
                CheckRightsAccounts {
                    closer,
                    mint,
                    token_account,
                },
            )
            .send_and_confirm()
        };
        assert_custom_code(check(), WRONG_MINT_AUTHORITY);

        fixture.edit_mint(&mint, |mint| {
            mint.mint_authority = None::<Address>.into();
            mint.freeze_authority = Some(other).into();
        });
        assert_custom_code(check(), WRONG_FREEZE_AUTHORITY);

        fixture.edit_mint(&mint, |mint| {
            mint.freeze_authority = None::<Address>.into();
        });
        assert_custom_code(check(), WRONG_CLOSE_AUTHORITY);

        fixture.edit_token_account(&token_account, |tokens| {
            tokens.close_authority = Some(other).into();
        });
        assert_custom_code(check(), WRONG_CLOSE_AUTHORITY);

        fixture.edit_token_account(&token_account, |tokens| {
            tokens.close_authority = Some(closer).into();
        });
        check().expect("nobody has a right the keys refuse");

        fixture.edit_token_account(&token_account, |tokens| {
            tokens.delegate = Some(other).into();
        });
        assert_custom_code(check(), WRONG_DELEGATE);
    }
}

#[test]
fn a_key_returns_the_error_written_on_it() {
    let fixture = Fixture::new();
    let other = Keypair::new().address();
    for (id, token_program) in [(1, TOKEN_PROGRAM_ID), (2, TOKEN_2022_PROGRAM_ID)] {
        fixture
            .create_unchecked(id, token_program)
            .expect("both accounts should be created");
        let (mint, token_account) = (mint_address(id), unchecked_token_address(id));
        let check = || fixture.check_with_own_errors(mint, token_account);
        check().expect("both accounts match every key");

        fixture.edit_token_account(&token_account, |tokens| {
            tokens.delegate = Some(other).into();
        });
        assert_custom_code(check(), OWN_DELEGATED_ACCOUNT);

        fixture.edit_token_account(&token_account, |tokens| tokens.owner = other);
        assert_custom_code(check(), WRONG_TOKEN_AUTHORITY);

        fixture.edit_token_account(&token_account, |tokens| tokens.mint = other);
        assert_custom_code(check(), OWN_WRONG_MINT);

        fixture.edit_mint(&mint, |mint| mint.freeze_authority = Some(other).into());
        assert_custom_code(check(), WRONG_FREEZE_AUTHORITY);

        fixture.edit_mint(&mint, |mint| mint.mint_authority = None::<Address>.into());
        assert_custom_code(check(), OWN_WRONG_MINT_AUTHORITY);

        fixture.edit_mint(&mint, |mint| mint.decimals = 9);
        assert_custom_code(check(), OWN_WRONG_DECIMALS);
    }

    fixture
        .create_unchecked_extended(3)
        .expect("both accounts should be created");
    let closable = fixture.check_with_own_errors(mint_address(3), unchecked_token_address(3));
    assert_custom_code(closable, OWN_CLOSABLE_MINT);
}

#[test]
fn init_unchecked_creates_the_written_extensions() {
    let fixture = Fixture::new();
    fixture
        .create_unchecked_extended(1)
        .expect("both accounts should be created");
    let data = fixture.rent_paid_data(&mint_address(1));
    let mint = StateWithExtensions::<state::Mint>::unpack(&data);
    let mint = mint.expect("the official reader should accept the mint");
    assert_eq!(extension_types(&mint), [ExtensionType::MintCloseAuthority]);
    let data = fixture.rent_paid_data(&unchecked_token_address(1));
    let account = StateWithExtensions::<state::Account>::unpack(&data);
    let account = account.expect("the official reader should accept the token account");
    assert_eq!(extension_types(&account), [ExtensionType::ImmutableOwner]);
}

#[test]
fn init_unchecked_refuses_an_address_that_holds_lamports() {
    for prefunded in [mint_address(1), unchecked_token_address(1)] {
        let fixture = Fixture::new();
        transfer_sol(&fixture.provider, &prefunded, 1_000_000).expect("the transfer should pass");
        let outcome = fixture.create_unchecked(1, TOKEN_PROGRAM_ID);
        assert_custom_code(outcome, SYSTEM_ACCOUNT_ALREADY_IN_USE);
    }
}
