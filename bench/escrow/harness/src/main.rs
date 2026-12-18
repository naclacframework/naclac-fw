//! Escrow benchmark harness. Loads each built escrow program into litesvm,
//! checks that it behaves like every other implementation, and writes the
//! compute units of each instruction and the `.so` size to a results file.
//!
//! Usage: `escrow-harness <bench/escrow directory> <results.json>`

use {
    base64::{engine::general_purpose::STANDARD, Engine as _},
    litesvm::{
        types::{FailedTransactionMetadata, TransactionMetadata},
        LiteSVM,
    },
    serde::Serialize,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_instruction_error::InstructionError,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    solana_transaction_error::TransactionError,
    std::{env, fs, path::Path},
};

type TxResult = Result<TransactionMetadata, Box<FailedTransactionMetadata>>;

const DISC_MAKE: [u8; 8] = [138, 227, 232, 77, 223, 166, 96, 197];
const DISC_TAKE: [u8; 8] = [149, 226, 52, 104, 6, 142, 230, 39];
const DISC_CANCEL: [u8; 8] = [232, 219, 223, 41, 219, 236, 220, 190];
const DISC_ACCOUNT: [u8; 8] = [19, 90, 148, 111, 55, 130, 229, 108];
const DISC_EVENT_CREATED: [u8; 8] = [70, 127, 105, 102, 92, 97, 7, 173];
const DISC_EVENT_EXCHANGED: [u8; 8] = [227, 173, 205, 57, 1, 154, 129, 42];
const DISC_EVENT_CANCELLED: [u8; 8] = [98, 241, 195, 122, 213, 0, 162, 161];

const ACCOUNT_LEN: usize = 121;
const SEED: &[u8] = b"escrow";
const ERROR_INVALID_MINT: u32 = 6000;
const ERROR_ZERO_AMOUNT: u32 = 6001;
const CANONICAL_BUMP: u8 = 255;
const MAX_GRIND_ATTEMPTS: usize = 1000;
const AIRDROP_LAMPORTS: u64 = 10_000_000_000;

const TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const MINT_LEN: usize = 82;
const TOKEN_ACCOUNT_LEN: usize = 165;
const MINT_RENT: u64 = 1_461_600;
const TOKEN_ACCOUNT_RENT: u64 = 2_039_280;
const DECIMALS_A: u8 = 6;
const DECIMALS_B: u8 = 9;

const MAKER_A_BALANCE: u64 = 1_000_000;
const TAKER_B_BALANCE: u64 = 10_000;
const AMOUNT_A: u64 = 1_000;
const AMOUNT_B: u64 = 500;
const CANCEL_AMOUNT_A: u64 = 700;
const CANCEL_AMOUNT_B: u64 = 300;

struct Implementation {
    key: &'static str,
    framework: &'static str,
    runtime: &'static str,
    layout: &'static str,
    so: &'static str,
    program_id: &'static str,
}

const IMPLEMENTATIONS: [Implementation; 8] = [
    Implementation {
        key: "naclac-pinocchio-bytemuck",
        framework: "naclac",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "naclac/target/deploy/escrow.so",
        program_id: "BUnzdon444sj9eHgaCNgnNk3ckdKc5xSgyax946Uuvau",
    },
    Implementation {
        key: "naclac-pinocchio-wincode",
        framework: "naclac",
        runtime: "pinocchio",
        layout: "wincode",
        so: "naclac/target/deploy/escrow_wincode_pinocchio.so",
        program_id: "GXHh7jtpFHtpvJRQWwgpU53diSw94MFoDTq2YeHmuDUu",
    },
    Implementation {
        key: "naclac-solana-bytemuck",
        framework: "naclac",
        runtime: "solana",
        layout: "bytemuck",
        so: "naclac/target/deploy/escrow_zc.so",
        program_id: "GmrTtURcvgzVZuw9ZD5vJV5taTvMwtCptzx9SbM9yVgv",
    },
    Implementation {
        key: "naclac-solana-wincode",
        framework: "naclac",
        runtime: "solana",
        layout: "wincode",
        so: "naclac/target/deploy/escrow_wincode.so",
        program_id: "FtAx9NQ3WdiTNerU2RnKDPrZLw3gXMJyrh7J9nkw8nUW",
    },
    Implementation {
        key: "naclac-solana-borsh",
        framework: "naclac",
        runtime: "solana",
        layout: "borsh",
        so: "naclac/target/deploy/escrow_borsh.so",
        program_id: "G5gui4RgZH8tjr6M6Js2yJqTcG9tVukUz8p27BNonEgT",
    },
    Implementation {
        key: "anchor-v1-solana-borsh",
        framework: "anchor-v1",
        runtime: "solana",
        layout: "borsh",
        so: "anchor-v1/target/deploy/escrow.so",
        program_id: "55555555555555555555555555555555555555555555",
    },
    Implementation {
        key: "anchor-v2-pinocchio-bytemuck",
        framework: "anchor-v2",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "anchor-v2/target/deploy/escrow.so",
        program_id: "33333333333333333333333333333333333333333333",
    },
    Implementation {
        key: "quasar-pinocchio-bytemuck",
        framework: "quasar",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "quasar/target/deploy/escrow.so",
        program_id: "44444444444444444444444444444444444444444444",
    },
];

#[derive(Serialize)]
struct ComputeUnits {
    make: u64,
    take: u64,
    cancel: u64,
}

#[derive(Serialize)]
struct Measured {
    key: &'static str,
    framework: &'static str,
    runtime: &'static str,
    layout: &'static str,
    program_id: &'static str,
    so_size_bytes: u64,
    compute_units: ComputeUnits,
}

#[derive(Serialize)]
struct Report {
    implementations: Vec<Measured>,
}

#[derive(Clone, Copy)]
struct MakeAccounts {
    maker: Address,
    mint_a: Address,
    mint_b: Address,
    escrow: Address,
    vault: Address,
    maker_token_a: Address,
}

#[derive(Clone, Copy)]
struct TakeAccounts {
    taker: Address,
    maker: Address,
    mint_a: Address,
    mint_b: Address,
    escrow: Address,
    vault: Address,
    taker_token_a: Address,
    taker_token_b: Address,
    maker_token_b: Address,
}

#[derive(Clone, Copy)]
struct CancelAccounts {
    maker: Address,
    mint_a: Address,
    escrow: Address,
    vault: Address,
    maker_token_a: Address,
}

fn token_program_id() -> Address {
    TOKEN_PROGRAM
        .parse()
        .unwrap_or_else(|_| panic!("the SPL Token program id is not a valid address"))
}

fn send(svm: &mut LiteSVM, instruction: Instruction, signer: &Keypair) -> TxResult {
    svm.expire_blockhash();
    let message = Message::new_with_blockhash(
        &[instruction],
        Some(&signer.pubkey()),
        &svm.latest_blockhash(),
    );
    let transaction = VersionedTransaction::try_new(VersionedMessage::Legacy(message), &[signer])
        .unwrap_or_else(|_| panic!("could not sign the transaction"));
    svm.send_transaction(transaction).map_err(Box::new)
}

fn make_instruction(
    program_id: Address,
    accounts: &MakeAccounts,
    id: u64,
    amount_a: u64,
    amount_b: u64,
) -> Instruction {
    let mut data = DISC_MAKE.to_vec();
    data.extend_from_slice(&id.to_le_bytes());
    data.extend_from_slice(&amount_a.to_le_bytes());
    data.extend_from_slice(&amount_b.to_le_bytes());
    Instruction {
        program_id,
        accounts: vec![
            AccountMeta::new(accounts.maker, true),
            AccountMeta::new_readonly(accounts.mint_a, false),
            AccountMeta::new_readonly(accounts.mint_b, false),
            AccountMeta::new(accounts.escrow, false),
            AccountMeta::new(accounts.vault, false),
            AccountMeta::new(accounts.maker_token_a, false),
            AccountMeta::new_readonly(token_program_id(), false),
            AccountMeta::new_readonly(Address::default(), false),
        ],
        data,
    }
}

fn take_instruction(program_id: Address, accounts: &TakeAccounts, id: u64) -> Instruction {
    let mut data = DISC_TAKE.to_vec();
    data.extend_from_slice(&id.to_le_bytes());
    Instruction {
        program_id,
        accounts: vec![
            AccountMeta::new(accounts.taker, true),
            AccountMeta::new(accounts.maker, false),
            AccountMeta::new_readonly(accounts.mint_a, false),
            AccountMeta::new_readonly(accounts.mint_b, false),
            AccountMeta::new(accounts.escrow, false),
            AccountMeta::new(accounts.vault, false),
            AccountMeta::new(accounts.taker_token_a, false),
            AccountMeta::new(accounts.taker_token_b, false),
            AccountMeta::new(accounts.maker_token_b, false),
            AccountMeta::new_readonly(token_program_id(), false),
            AccountMeta::new_readonly(Address::default(), false),
        ],
        data,
    }
}

fn cancel_instruction(program_id: Address, accounts: &CancelAccounts, id: u64) -> Instruction {
    let mut data = DISC_CANCEL.to_vec();
    data.extend_from_slice(&id.to_le_bytes());
    Instruction {
        program_id,
        accounts: vec![
            AccountMeta::new(accounts.maker, true),
            AccountMeta::new_readonly(accounts.mint_a, false),
            AccountMeta::new(accounts.escrow, false),
            AccountMeta::new(accounts.vault, false),
            AccountMeta::new(accounts.maker_token_a, false),
            AccountMeta::new_readonly(token_program_id(), false),
            AccountMeta::new_readonly(Address::default(), false),
        ],
        data,
    }
}

fn put_mint(svm: &mut LiteSVM, key: &str, address: Address, decimals: u8) {
    let mut data = vec![0u8; MINT_LEN];
    data[44] = decimals;
    data[45] = 1;
    svm.set_account(
        address,
        Account {
            lamports: MINT_RENT,
            data,
            owner: token_program_id(),
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap_or_else(|_| panic!("{key}: could not place a mint account"));
}

fn put_token(
    svm: &mut LiteSVM,
    key: &str,
    address: Address,
    mint: Address,
    owner: Address,
    amount: u64,
) {
    let mut data = vec![0u8; TOKEN_ACCOUNT_LEN];
    data[0..32].copy_from_slice(mint.as_ref());
    data[32..64].copy_from_slice(owner.as_ref());
    data[64..72].copy_from_slice(&amount.to_le_bytes());
    data[108] = 1;
    svm.set_account(
        address,
        Account {
            lamports: TOKEN_ACCOUNT_RENT,
            data,
            owner: token_program_id(),
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap_or_else(|_| panic!("{key}: could not place a token account"));
}

fn token_amount(svm: &LiteSVM, key: &str, address: &Address) -> u64 {
    let account = svm
        .get_account(address)
        .unwrap_or_else(|| panic!("{key}: a token account does not exist"));
    u64::from_le_bytes(account.data[64..72].try_into().unwrap())
}

fn lamports_of(svm: &LiteSVM, key: &str, address: &Address) -> u64 {
    svm.get_account(address)
        .unwrap_or_else(|| panic!("{key}: an account does not exist"))
        .lamports
}

fn assert_closed(svm: &LiteSVM, key: &str, what: &str, address: &Address) {
    let closed = match svm.get_account(address) {
        None => true,
        Some(account) => account.lamports == 0,
    };
    assert!(closed, "{key}: {what} is still open");
}

fn escrow_address(program_id: &Address, maker: &Address, id: u64) -> (Address, u8) {
    Address::find_program_address(&[SEED, maker.as_ref(), &id.to_le_bytes()], program_id)
}

fn maker_with_first_bump(key: &str, program_id: &Address, id: u64) -> Keypair {
    (0..MAX_GRIND_ATTEMPTS)
        .map(|_| Keypair::new())
        .find(|maker| escrow_address(program_id, &maker.pubkey(), id).1 == CANONICAL_BUMP)
        .unwrap_or_else(|| {
            panic!(
                "{key}: no maker with canonical bump {CANONICAL_BUMP} in {MAX_GRIND_ATTEMPTS} attempts"
            )
        })
}

struct ExpectedEscrow {
    maker: Address,
    mint_a: Address,
    mint_b: Address,
    amount_a: u64,
    amount_b: u64,
}

fn assert_escrow(
    svm: &LiteSVM,
    key: &str,
    program_id: &Address,
    escrow: &Address,
    expected: &ExpectedEscrow,
) {
    let account = svm
        .get_account(escrow)
        .unwrap_or_else(|| panic!("{key}: the escrow account does not exist"));
    assert!(
        account.owner == *program_id,
        "{key}: the escrow account is not owned by the program"
    );
    assert!(
        account.data.len() == ACCOUNT_LEN,
        "{key}: the escrow account holds {} bytes, expected {ACCOUNT_LEN}",
        account.data.len()
    );
    let mut expected_data = DISC_ACCOUNT.to_vec();
    expected_data.extend_from_slice(expected.maker.as_ref());
    expected_data.extend_from_slice(expected.mint_a.as_ref());
    expected_data.extend_from_slice(expected.mint_b.as_ref());
    expected_data.extend_from_slice(&expected.amount_a.to_le_bytes());
    expected_data.extend_from_slice(&expected.amount_b.to_le_bytes());
    expected_data.push(CANONICAL_BUMP);
    assert!(
        account.data == expected_data,
        "{key}: the escrow account holds {:?}, expected {expected_data:?}",
        account.data
    );
}

fn assert_event(key: &str, meta: &TransactionMetadata, discriminator: [u8; 8], fields: &[&[u8]]) {
    let mut payloads = meta
        .logs
        .iter()
        .filter_map(|line| line.strip_prefix("Program data: "));
    let payload = payloads
        .next()
        .unwrap_or_else(|| panic!("{key}: no event was logged"));
    assert!(
        payloads.next().is_none(),
        "{key}: more than one event was logged"
    );
    let decoded = STANDARD
        .decode(payload)
        .unwrap_or_else(|_| panic!("{key}: the event log is not one base64 value"));
    let mut expected = discriminator.to_vec();
    for field in fields {
        expected.extend_from_slice(field);
    }
    assert!(
        decoded == expected,
        "{key}: the event is {decoded:?}, expected {expected:?}"
    );
}

fn assert_custom_error(key: &str, what: &str, result: TxResult, code: u32) {
    let expected = TransactionError::InstructionError(0, InstructionError::Custom(code));
    match result {
        Ok(_) => panic!("{key}: {what} succeeded, expected custom error {code}"),
        Err(failed) => assert!(
            failed.err == expected,
            "{key}: {what} failed with {:?}, expected custom error {code}",
            failed.err
        ),
    }
}

fn assert_fails(key: &str, what: &str, result: TxResult) {
    assert!(result.is_err(), "{key}: {what} succeeded, expected a failure");
}

fn measure(directory: &Path, implementation: &Implementation) -> Measured {
    let key = implementation.key;
    let so_path = directory.join(implementation.so);
    let program_bytes = fs::read(&so_path).unwrap_or_else(|_| {
        panic!(
            "{key}: {} does not exist or cannot be read; build the program first",
            so_path.display()
        )
    });
    let program_id: Address = implementation.program_id.parse().unwrap_or_else(|_| {
        panic!(
            "{key}: program id {} is not a valid address",
            implementation.program_id
        )
    });

    let mut svm = LiteSVM::new();
    svm.add_program(program_id, &program_bytes)
        .unwrap_or_else(|_| panic!("{key}: litesvm rejected the program"));

    let mint_a = Keypair::new().pubkey();
    let mint_b = Keypair::new().pubkey();
    let other_mint_a = Keypair::new().pubkey();
    let other_mint_b = Keypair::new().pubkey();
    put_mint(&mut svm, key, mint_a, DECIMALS_A);
    put_mint(&mut svm, key, mint_b, DECIMALS_B);
    put_mint(&mut svm, key, other_mint_a, DECIMALS_A);
    put_mint(&mut svm, key, other_mint_b, DECIMALS_B);

    let taker = Keypair::new();
    let intruder = Keypair::new();
    for keypair in [&taker, &intruder] {
        svm.airdrop(&keypair.pubkey(), AIRDROP_LAMPORTS)
            .unwrap_or_else(|_| panic!("{key}: airdrop failed"));
    }

    let id = 1u64;
    let maker = maker_with_first_bump(key, &program_id, id);
    svm.airdrop(&maker.pubkey(), AIRDROP_LAMPORTS)
        .unwrap_or_else(|_| panic!("{key}: airdrop to the maker failed"));
    let (escrow, bump) = escrow_address(&program_id, &maker.pubkey(), id);
    assert!(
        bump == CANONICAL_BUMP,
        "{key}: the escrow PDA bump is {bump}, expected {CANONICAL_BUMP}"
    );

    let vault = Keypair::new().pubkey();
    let maker_a = Keypair::new().pubkey();
    let maker_b = Keypair::new().pubkey();
    let maker_b_spare = Keypair::new().pubkey();
    let taker_a = Keypair::new().pubkey();
    let taker_b = Keypair::new().pubkey();
    put_token(&mut svm, key, vault, mint_a, escrow, 0);
    put_token(&mut svm, key, maker_a, mint_a, maker.pubkey(), MAKER_A_BALANCE);
    put_token(&mut svm, key, maker_b, mint_b, maker.pubkey(), 0);
    put_token(
        &mut svm,
        key,
        maker_b_spare,
        mint_b,
        maker.pubkey(),
        TAKER_B_BALANCE,
    );
    put_token(&mut svm, key, taker_a, mint_a, taker.pubkey(), 0);
    put_token(&mut svm, key, taker_b, mint_b, taker.pubkey(), TAKER_B_BALANCE);

    let make_accounts = MakeAccounts {
        maker: maker.pubkey(),
        mint_a,
        mint_b,
        escrow,
        vault,
        maker_token_a: maker_a,
    };

    let zero_id = 9u64;
    let (zero_escrow, _) = escrow_address(&program_id, &maker.pubkey(), zero_id);
    let zero_vault = Keypair::new().pubkey();
    put_token(&mut svm, key, zero_vault, mint_a, zero_escrow, 0);
    let zero_accounts = MakeAccounts {
        escrow: zero_escrow,
        vault: zero_vault,
        ..make_accounts
    };
    assert_custom_error(
        key,
        "make with a zero amount_a",
        send(
            &mut svm,
            make_instruction(program_id, &zero_accounts, zero_id, 0, AMOUNT_B),
            &maker,
        ),
        ERROR_ZERO_AMOUNT,
    );
    assert_custom_error(
        key,
        "make with a zero amount_b",
        send(
            &mut svm,
            make_instruction(program_id, &zero_accounts, zero_id, AMOUNT_A, 0),
            &maker,
        ),
        ERROR_ZERO_AMOUNT,
    );
    assert_fails(
        key,
        "make with the same mint twice",
        send(
            &mut svm,
            make_instruction(
                program_id,
                &MakeAccounts {
                    mint_b: mint_a,
                    ..zero_accounts
                },
                zero_id,
                AMOUNT_A,
                AMOUNT_B,
            ),
            &maker,
        ),
    );

    let make = send(
        &mut svm,
        make_instruction(program_id, &make_accounts, id, AMOUNT_A, AMOUNT_B),
        &maker,
    )
    .unwrap_or_else(|failed| panic!("{key}: make failed with {:?}", failed.err));
    assert_escrow(
        &svm,
        key,
        &program_id,
        &escrow,
        &ExpectedEscrow {
            maker: maker.pubkey(),
            mint_a,
            mint_b,
            amount_a: AMOUNT_A,
            amount_b: AMOUNT_B,
        },
    );
    assert_event(
        key,
        &make,
        DISC_EVENT_CREATED,
        &[
            maker.pubkey().as_ref(),
            &AMOUNT_A.to_le_bytes(),
            &AMOUNT_B.to_le_bytes(),
        ],
    );
    assert!(
        token_amount(&svm, key, &vault) == AMOUNT_A,
        "{key}: make did not move amount_a into the vault"
    );
    assert!(
        token_amount(&svm, key, &maker_a) == MAKER_A_BALANCE - AMOUNT_A,
        "{key}: make did not take amount_a from the maker"
    );

    assert_fails(
        key,
        "a second make with the same id",
        send(
            &mut svm,
            make_instruction(program_id, &make_accounts, id, AMOUNT_A, AMOUNT_B),
            &maker,
        ),
    );

    let take_accounts = TakeAccounts {
        taker: taker.pubkey(),
        maker: maker.pubkey(),
        mint_a,
        mint_b,
        escrow,
        vault,
        taker_token_a: taker_a,
        taker_token_b: taker_b,
        maker_token_b: maker_b,
    };

    assert_fails(
        key,
        "take by the maker",
        send(
            &mut svm,
            take_instruction(
                program_id,
                &TakeAccounts {
                    taker: maker.pubkey(),
                    taker_token_a: maker_a,
                    taker_token_b: maker_b_spare,
                    ..take_accounts
                },
                id,
            ),
            &maker,
        ),
    );

    let wrong_taker_b = Keypair::new().pubkey();
    let wrong_maker_b = Keypair::new().pubkey();
    put_token(
        &mut svm,
        key,
        wrong_taker_b,
        other_mint_b,
        taker.pubkey(),
        TAKER_B_BALANCE,
    );
    put_token(&mut svm, key, wrong_maker_b, other_mint_b, maker.pubkey(), 0);
    assert_custom_error(
        key,
        "take with another mint_b",
        send(
            &mut svm,
            take_instruction(
                program_id,
                &TakeAccounts {
                    mint_b: other_mint_b,
                    taker_token_b: wrong_taker_b,
                    maker_token_b: wrong_maker_b,
                    ..take_accounts
                },
                id,
            ),
            &taker,
        ),
        ERROR_INVALID_MINT,
    );

    let maker_lamports_before = lamports_of(&svm, key, &maker.pubkey());
    let escrow_lamports = lamports_of(&svm, key, &escrow);
    let vault_lamports = lamports_of(&svm, key, &vault);
    let take = send(
        &mut svm,
        take_instruction(program_id, &take_accounts, id),
        &taker,
    )
    .unwrap_or_else(|failed| panic!("{key}: take failed with {:?}", failed.err));
    assert_event(
        key,
        &take,
        DISC_EVENT_EXCHANGED,
        &[
            taker.pubkey().as_ref(),
            &AMOUNT_A.to_le_bytes(),
            &AMOUNT_B.to_le_bytes(),
        ],
    );
    assert!(
        token_amount(&svm, key, &taker_a) == AMOUNT_A,
        "{key}: take did not pay amount_a to the taker"
    );
    assert!(
        token_amount(&svm, key, &taker_b) == TAKER_B_BALANCE - AMOUNT_B,
        "{key}: take did not take amount_b from the taker"
    );
    assert!(
        token_amount(&svm, key, &maker_b) == AMOUNT_B,
        "{key}: take did not pay amount_b to the maker"
    );
    assert_closed(&svm, key, "the vault after take", &vault);
    assert_closed(&svm, key, "the escrow after take", &escrow);
    assert!(
        lamports_of(&svm, key, &maker.pubkey())
            == maker_lamports_before + escrow_lamports + vault_lamports,
        "{key}: take did not send the escrow and vault lamports to the maker"
    );

    assert_fails(
        key,
        "a second take",
        send(
            &mut svm,
            take_instruction(program_id, &take_accounts, id),
            &taker,
        ),
    );

    let cancel_id = 2u64;
    let cancel_maker = maker_with_first_bump(key, &program_id, cancel_id);
    svm.airdrop(&cancel_maker.pubkey(), AIRDROP_LAMPORTS)
        .unwrap_or_else(|_| panic!("{key}: airdrop to the second maker failed"));
    let (cancel_escrow, _) = escrow_address(&program_id, &cancel_maker.pubkey(), cancel_id);
    let cancel_vault = Keypair::new().pubkey();
    let cancel_maker_a = Keypair::new().pubkey();
    put_token(&mut svm, key, cancel_vault, mint_a, cancel_escrow, 0);
    put_token(
        &mut svm,
        key,
        cancel_maker_a,
        mint_a,
        cancel_maker.pubkey(),
        MAKER_A_BALANCE,
    );
    send(
        &mut svm,
        make_instruction(
            program_id,
            &MakeAccounts {
                maker: cancel_maker.pubkey(),
                mint_a,
                mint_b,
                escrow: cancel_escrow,
                vault: cancel_vault,
                maker_token_a: cancel_maker_a,
            },
            cancel_id,
            CANCEL_AMOUNT_A,
            CANCEL_AMOUNT_B,
        ),
        &cancel_maker,
    )
    .unwrap_or_else(|failed| panic!("{key}: the second make failed with {:?}", failed.err));

    let cancel_accounts = CancelAccounts {
        maker: cancel_maker.pubkey(),
        mint_a,
        escrow: cancel_escrow,
        vault: cancel_vault,
        maker_token_a: cancel_maker_a,
    };

    let intruder_a = Keypair::new().pubkey();
    put_token(&mut svm, key, intruder_a, mint_a, intruder.pubkey(), 0);
    assert_fails(
        key,
        "cancel by a signer who is not the maker",
        send(
            &mut svm,
            cancel_instruction(
                program_id,
                &CancelAccounts {
                    maker: intruder.pubkey(),
                    maker_token_a: intruder_a,
                    ..cancel_accounts
                },
                cancel_id,
            ),
            &intruder,
        ),
    );

    let wrong_vault = Keypair::new().pubkey();
    let wrong_maker_a = Keypair::new().pubkey();
    put_token(
        &mut svm,
        key,
        wrong_vault,
        other_mint_a,
        cancel_escrow,
        CANCEL_AMOUNT_A,
    );
    put_token(
        &mut svm,
        key,
        wrong_maker_a,
        other_mint_a,
        cancel_maker.pubkey(),
        0,
    );
    assert_custom_error(
        key,
        "cancel with another mint_a",
        send(
            &mut svm,
            cancel_instruction(
                program_id,
                &CancelAccounts {
                    mint_a: other_mint_a,
                    vault: wrong_vault,
                    maker_token_a: wrong_maker_a,
                    ..cancel_accounts
                },
                cancel_id,
            ),
            &cancel_maker,
        ),
        ERROR_INVALID_MINT,
    );

    let cancel_maker_lamports_before = lamports_of(&svm, key, &cancel_maker.pubkey());
    let cancel_escrow_lamports = lamports_of(&svm, key, &cancel_escrow);
    let cancel_vault_lamports = lamports_of(&svm, key, &cancel_vault);
    let cancel = send(
        &mut svm,
        cancel_instruction(program_id, &cancel_accounts, cancel_id),
        &cancel_maker,
    )
    .unwrap_or_else(|failed| panic!("{key}: cancel failed with {:?}", failed.err));
    assert_event(
        key,
        &cancel,
        DISC_EVENT_CANCELLED,
        &[cancel_maker.pubkey().as_ref(), &CANCEL_AMOUNT_A.to_le_bytes()],
    );
    assert!(
        token_amount(&svm, key, &cancel_maker_a) == MAKER_A_BALANCE,
        "{key}: cancel did not return amount_a to the maker"
    );
    assert_closed(&svm, key, "the vault after cancel", &cancel_vault);
    assert_closed(&svm, key, "the escrow after cancel", &cancel_escrow);
    assert!(
        lamports_of(&svm, key, &cancel_maker.pubkey())
            == cancel_maker_lamports_before + cancel_escrow_lamports + cancel_vault_lamports
                - cancel.fee,
        "{key}: cancel did not send the escrow and vault lamports to the maker"
    );

    let so_size_bytes = fs::metadata(&so_path)
        .unwrap_or_else(|_| panic!("{key}: cannot read the size of {}", so_path.display()))
        .len();

    Measured {
        key,
        framework: implementation.framework,
        runtime: implementation.runtime,
        layout: implementation.layout,
        program_id: implementation.program_id,
        so_size_bytes,
        compute_units: ComputeUnits {
            make: make.compute_units_consumed,
            take: take.compute_units_consumed,
            cancel: cancel.compute_units_consumed,
        },
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [directory, output] = arguments.as_slice() else {
        panic!("usage: escrow-harness <bench/escrow directory> <results.json>");
    };

    let implementations = IMPLEMENTATIONS
        .iter()
        .map(|implementation| measure(Path::new(directory), implementation))
        .collect();

    let json = serde_json::to_string_pretty(&Report { implementations })
        .unwrap_or_else(|_| panic!("could not serialize the results"));
    fs::write(output, json).unwrap_or_else(|_| panic!("could not write {output}"));
}
