//! Counter benchmark harness. Loads each built counter program into litesvm,
//! checks that it behaves like every other implementation, and writes the
//! compute units of each instruction and the `.so` size to a results file.
//!
//! Usage: `counter-harness <bench/counter directory> <results.json>`

use {
    base64::{engine::general_purpose::STANDARD, Engine as _},
    litesvm::{
        types::{FailedTransactionMetadata, TransactionMetadata},
        LiteSVM,
    },
    serde::Serialize,
    solana_address::Address,
    solana_clock::Clock,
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

const DISC_INITIALIZE: [u8; 8] = [175, 175, 109, 31, 13, 152, 155, 237];
const DISC_INCREMENT: [u8; 8] = [11, 18, 104, 9, 104, 174, 59, 33];
const DISC_DECREMENT: [u8; 8] = [106, 227, 168, 59, 248, 27, 150, 101];
const DISC_ACCOUNT: [u8; 8] = [255, 176, 4, 245, 188, 253, 124, 25];
const DISC_EVENT_INCREMENTED: [u8; 8] = [219, 181, 183, 220, 88, 58, 114, 198];
const DISC_EVENT_DECREMENTED: [u8; 8] = [226, 125, 172, 123, 14, 241, 63, 92];

const ACCOUNT_LEN: usize = 48;
const SEED: &[u8] = b"counter";
const ERROR_UNAUTHORIZED: u32 = 6000;
const ERROR_UNDERFLOW: u32 = 6001;
const ERROR_OVERFLOW: u32 = 6002;
const CLOCK_TIMESTAMP: i64 = 1_700_000_000;
const AIRDROP_LAMPORTS: u64 = 10_000_000_000;
const CANONICAL_BUMP: u8 = 255;
const MAX_GRIND_ATTEMPTS: usize = 1000;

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
        so: "naclac/target/deploy/counter.so",
        program_id: "3ssHbWJWpTnjkVjycjTecdnfSN4STz3iENDdLw8o6gdM",
    },
    Implementation {
        key: "naclac-pinocchio-wincode",
        framework: "naclac",
        runtime: "pinocchio",
        layout: "wincode",
        so: "naclac/target/deploy/counter_wincode_pinocchio.so",
        program_id: "2RwdRpkAspLvMXSs2me1BnbHWLerUuvR9i11TuUfT8XF",
    },
    Implementation {
        key: "naclac-solana-bytemuck",
        framework: "naclac",
        runtime: "solana",
        layout: "bytemuck",
        so: "naclac/target/deploy/counter_zc.so",
        program_id: "3377S5KVHgDPDr57MdjSHeRdEmfp7ho8mQLKaXvViGrM",
    },
    Implementation {
        key: "naclac-solana-wincode",
        framework: "naclac",
        runtime: "solana",
        layout: "wincode",
        so: "naclac/target/deploy/counter_wincode.so",
        program_id: "DDmzYuMpywidtCzyfR8PVjEvR4jeNKGpBjGHE419kKPZ",
    },
    Implementation {
        key: "naclac-solana-borsh",
        framework: "naclac",
        runtime: "solana",
        layout: "borsh",
        so: "naclac/target/deploy/counter_borsh.so",
        program_id: "BKPVSL9FUrPfdEzdiXQxyzgS46ktA1YYGVo52o3g2k1",
    },
    Implementation {
        key: "anchor-v1-solana-borsh",
        framework: "anchor-v1",
        runtime: "solana",
        layout: "borsh",
        so: "anchor-v1/target/deploy/counter.so",
        program_id: "B7ihZyoXZ1fwAY3TugkiFJ6SXkzJwMuQrxrekBaSmn32",
    },
    Implementation {
        key: "anchor-v2-pinocchio-bytemuck",
        framework: "anchor-v2",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "anchor-v2/target/deploy/counter.so",
        program_id: "66666666666666666666666666666666666666666666",
    },
    Implementation {
        key: "quasar-pinocchio-bytemuck",
        framework: "quasar",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "quasar/target/deploy/counter.so",
        program_id: "1ydC12qjHawYJbjkRyz4jBwd2MAVYngKCnhT8DBsH8K",
    },
];

#[derive(Serialize)]
struct ComputeUnits {
    initialize: u64,
    increment: u64,
    decrement: u64,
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

fn initialize_instruction(program_id: Address, payer: Address, counter: Address) -> Instruction {
    Instruction {
        program_id,
        accounts: vec![
            AccountMeta::new(payer, true),
            AccountMeta::new(counter, false),
            AccountMeta::new_readonly(Address::default(), false),
        ],
        data: DISC_INITIALIZE.to_vec(),
    }
}

fn authority_instruction(
    program_id: Address,
    discriminator: [u8; 8],
    authority: Address,
    counter: Address,
) -> Instruction {
    Instruction {
        program_id,
        accounts: vec![
            AccountMeta::new(authority, true),
            AccountMeta::new(counter, false),
        ],
        data: discriminator.to_vec(),
    }
}

fn read_counter(
    svm: &LiteSVM,
    key: &str,
    program_id: &Address,
    counter: &Address,
) -> (u64, Address) {
    let account = svm
        .get_account(counter)
        .unwrap_or_else(|| panic!("{key}: the counter account does not exist"));
    assert!(
        account.owner == *program_id,
        "{key}: the counter account is not owned by the program"
    );
    assert!(
        account.data.len() == ACCOUNT_LEN,
        "{key}: the counter account holds {} bytes, expected {ACCOUNT_LEN}",
        account.data.len()
    );
    assert!(
        account.data[..8] == DISC_ACCOUNT,
        "{key}: the counter account has the wrong discriminator"
    );
    let count = u64::from_le_bytes(account.data[8..16].try_into().unwrap());
    let authority = Address::new_from_array(account.data[16..48].try_into().unwrap());
    (count, authority)
}

fn assert_event(
    key: &str,
    meta: &TransactionMetadata,
    discriminator: [u8; 8],
    new_count: u64,
) {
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
    expected.extend_from_slice(&new_count.to_le_bytes());
    expected.extend_from_slice(&CLOCK_TIMESTAMP.to_le_bytes());
    assert!(
        decoded == expected,
        "{key}: the event is {decoded:?}, expected {expected:?}"
    );
}

fn assert_no_event(key: &str, meta: &TransactionMetadata) {
    assert!(
        !meta
            .logs
            .iter()
            .any(|line| line.starts_with("Program data: ")),
        "{key}: initialize logged an event"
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

fn counter_address(program_id: &Address, authority: &Address) -> (Address, u8) {
    Address::find_program_address(&[SEED, authority.as_ref()], program_id)
}

fn payer_with_first_bump(key: &str, program_id: &Address) -> Keypair {
    (0..MAX_GRIND_ATTEMPTS)
        .map(|_| Keypair::new())
        .find(|payer| counter_address(program_id, &payer.pubkey()).1 == CANONICAL_BUMP)
        .unwrap_or_else(|| {
            panic!(
                "{key}: no payer with canonical bump {CANONICAL_BUMP} in {MAX_GRIND_ATTEMPTS} attempts"
            )
        })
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
    svm.set_sysvar(&Clock {
        unix_timestamp: CLOCK_TIMESTAMP,
        ..Clock::default()
    });

    let payer = payer_with_first_bump(key, &program_id);
    let intruder = Keypair::new();
    svm.airdrop(&payer.pubkey(), AIRDROP_LAMPORTS)
        .unwrap_or_else(|_| panic!("{key}: airdrop to the payer failed"));
    svm.airdrop(&intruder.pubkey(), AIRDROP_LAMPORTS)
        .unwrap_or_else(|_| panic!("{key}: airdrop to the intruder failed"));

    let (counter, bump) = counter_address(&program_id, &payer.pubkey());
    assert!(
        bump == CANONICAL_BUMP,
        "{key}: the counter PDA bump is {bump}, expected {CANONICAL_BUMP}"
    );

    let initialize = send(
        &mut svm,
        initialize_instruction(program_id, payer.pubkey(), counter),
        &payer,
    )
    .unwrap_or_else(|failed| panic!("{key}: initialize failed with {:?}", failed.err));
    assert_no_event(key, &initialize);
    let (count, authority) = read_counter(&svm, key, &program_id, &counter);
    assert!(count == 0, "{key}: initialize left count {count}, expected 0");
    assert!(
        authority == payer.pubkey(),
        "{key}: initialize did not set the authority to the payer"
    );

    assert_fails(
        key,
        "a second initialize",
        send(
            &mut svm,
            initialize_instruction(program_id, payer.pubkey(), counter),
            &payer,
        ),
    );

    let increment = send(
        &mut svm,
        authority_instruction(program_id, DISC_INCREMENT, payer.pubkey(), counter),
        &payer,
    )
    .unwrap_or_else(|failed| panic!("{key}: increment failed with {:?}", failed.err));
    assert_event(key, &increment, DISC_EVENT_INCREMENTED, 1);
    let (count, _) = read_counter(&svm, key, &program_id, &counter);
    assert!(count == 1, "{key}: increment left count {count}, expected 1");

    let real_account = svm
        .get_account(&counter)
        .unwrap_or_else(|| panic!("{key}: the counter account does not exist"));
    let (intruder_counter, _) = counter_address(&program_id, &intruder.pubkey());
    svm.set_account(intruder_counter, real_account.clone())
        .unwrap_or_else(|_| panic!("{key}: could not place the counter at the intruder PDA"));
    let fake_counter = Keypair::new().pubkey();
    svm.set_account(fake_counter, real_account)
        .unwrap_or_else(|_| panic!("{key}: could not place the copy of the counter account"));

    assert_custom_error(
        key,
        "increment by a non-authority at its own PDA",
        send(
            &mut svm,
            authority_instruction(
                program_id,
                DISC_INCREMENT,
                intruder.pubkey(),
                intruder_counter,
            ),
            &intruder,
        ),
        ERROR_UNAUTHORIZED,
    );
    assert_fails(
        key,
        "increment by a signer on another authority's counter",
        send(
            &mut svm,
            authority_instruction(program_id, DISC_INCREMENT, intruder.pubkey(), counter),
            &intruder,
        ),
    );
    assert_fails(
        key,
        "increment on an account that is not the counter PDA",
        send(
            &mut svm,
            authority_instruction(program_id, DISC_INCREMENT, payer.pubkey(), fake_counter),
            &payer,
        ),
    );

    let decrement = send(
        &mut svm,
        authority_instruction(program_id, DISC_DECREMENT, payer.pubkey(), counter),
        &payer,
    )
    .unwrap_or_else(|failed| panic!("{key}: decrement failed with {:?}", failed.err));
    assert_event(key, &decrement, DISC_EVENT_DECREMENTED, 0);
    let (count, _) = read_counter(&svm, key, &program_id, &counter);
    assert!(count == 0, "{key}: decrement left count {count}, expected 0");

    assert_custom_error(
        key,
        "decrement by a non-authority at its own PDA",
        send(
            &mut svm,
            authority_instruction(
                program_id,
                DISC_DECREMENT,
                intruder.pubkey(),
                intruder_counter,
            ),
            &intruder,
        ),
        ERROR_UNAUTHORIZED,
    );

    assert_custom_error(
        key,
        "decrement at zero",
        send(
            &mut svm,
            authority_instruction(program_id, DISC_DECREMENT, payer.pubkey(), counter),
            &payer,
        ),
        ERROR_UNDERFLOW,
    );

    let mut account = svm
        .get_account(&counter)
        .unwrap_or_else(|| panic!("{key}: the counter account does not exist"));
    account.data[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    svm.set_account(counter, account)
        .unwrap_or_else(|_| panic!("{key}: could not set the counter to the maximum"));
    assert_custom_error(
        key,
        "increment at the maximum",
        send(
            &mut svm,
            authority_instruction(program_id, DISC_INCREMENT, payer.pubkey(), counter),
            &payer,
        ),
        ERROR_OVERFLOW,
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
            initialize: initialize.compute_units_consumed,
            increment: increment.compute_units_consumed,
            decrement: decrement.compute_units_consumed,
        },
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [directory, output] = arguments.as_slice() else {
        panic!("usage: counter-harness <bench/counter directory> <results.json>");
    };

    let implementations = IMPLEMENTATIONS
        .iter()
        .map(|implementation| measure(Path::new(directory), implementation))
        .collect();

    let json = serde_json::to_string_pretty(&Report { implementations })
        .unwrap_or_else(|_| panic!("could not serialize the results"));
    fs::write(output, json).unwrap_or_else(|_| panic!("could not write {output}"));
}
