//! Treasury benchmark harness. Loads each built treasury program into litesvm,
//! checks that it behaves like every other implementation, by behaviour (it
//! never decodes an account), and writes the compute units of each instruction
//! and the `.so` size to a results file.
//!
//! Usage: `treasury-harness <bench/treasury directory> <results.json>`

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
    solana_rent::Rent,
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    solana_transaction_error::TransactionError,
    std::{env, fs, path::Path},
};

type TxResult = Result<TransactionMetadata, Box<FailedTransactionMetadata>>;

const DISC_CREATE_TREASURY: [u8; 8] = [254, 98, 217, 51, 25, 88, 140, 45];
const DISC_ADD_MEMBER: [u8; 8] = [13, 116, 123, 130, 126, 198, 57, 34];
const DISC_REMOVE_MEMBER: [u8; 8] = [171, 57, 231, 150, 167, 128, 18, 55];
const DISC_SET_STATUS: [u8; 8] = [181, 184, 224, 203, 193, 29, 177, 224];
const DISC_DEPOSIT: [u8; 8] = [242, 35, 198, 137, 82, 225, 242, 182];
const DISC_PROPOSE: [u8; 8] = [93, 253, 82, 168, 118, 33, 102, 90];
const DISC_APPROVE: [u8; 8] = [69, 74, 217, 36, 115, 117, 97, 76];
const DISC_EXECUTE: [u8; 8] = [130, 221, 242, 154, 13, 193, 189, 29];
const DISC_CLOSE_PROPOSAL: [u8; 8] = [213, 178, 139, 19, 50, 191, 82, 245];
const DISC_INIT_NOTE: [u8; 8] = [210, 21, 99, 159, 132, 44, 76, 125];
const DISC_RESIZE_NOTE: [u8; 8] = [144, 107, 128, 182, 103, 49, 187, 31];
const DISC_MERGE_NOTES: [u8; 8] = [64, 216, 100, 8, 81, 192, 32, 98];
const DISC_MIGRATE_NOTE: [u8; 8] = [85, 138, 35, 209, 197, 61, 254, 115];
const DISC_EVENT_CREATED: [u8; 8] = [190, 59, 58, 105, 76, 234, 21, 199];
const DISC_EVENT_DEPOSITED: [u8; 8] = [111, 141, 26, 45, 161, 35, 100, 57];
const DISC_EVENT_EXECUTED: [u8; 8] = [92, 213, 189, 201, 101, 83, 111, 83];

const ERR_INVALID_THRESHOLD: u32 = 6000;
const ERR_MEMBERS_FULL: u32 = 6001;
const ERR_ALREADY_MEMBER: u32 = 6002;
const ERR_NOT_A_MEMBER: u32 = 6003;
const ERR_BELOW_THRESHOLD: u32 = 6004;
const ERR_PAUSED: u32 = 6005;
const ERR_SAME_STATUS: u32 = 6006;
const ERR_ZERO_AMOUNT: u32 = 6007;
const ERR_INVALID_PROPOSAL_ID: u32 = 6009;
const ERR_DEADLINE_PASSED: u32 = 6010;
const ERR_ALREADY_APPROVED: u32 = 6011;
const ERR_ALREADY_EXECUTED: u32 = 6012;
const ERR_NOT_EXECUTED: u32 = 6013;
const ERR_NOT_ENOUGH_APPROVALS: u32 = 6014;
const ERR_INSUFFICIENT_FUNDS: u32 = 6015;
const ERR_NOT_NOTE_AUTHORITY: u32 = 6016;
const ERR_INSUFFICIENT_COUNT: u32 = 6017;
const ERR_INVALID_SPACE: u32 = 6018;

const CANONICAL_BUMP: u8 = 255;
const MAX_GRIND_ATTEMPTS: usize = 2000;
const AIRDROP_LAMPORTS: u64 = 20_000_000_000;
const CLOCK_START: i64 = 1_700_000_000;
const THRESHOLD: u8 = 2;
const DEPOSIT_AMOUNT: u64 = 1_000_000_000;
const PAYOUT_AMOUNT: u64 = 400_000_000;
const SMALL_AMOUNT: u64 = 100_000;
const HUGE_AMOUNT: u64 = 5_000_000_000;
const NOTE_SIZE: u64 = 57;
const RESIZED_NOTE_SIZE: u64 = 157;
const MIGRATED_NOTE_SIZE: u64 = 65;
const NOTE_LIMIT: u64 = 100;

const ID_MAIN: u64 = 0;
const ID_WITH_NOTE: u64 = 1;
const ID_TO_VAULT: u64 = 2;
const ID_HUGE: u64 = 3;
const ID_STALE: u64 = 4;
const ID_EXPIRING: u64 = 5;

const ERR_NACLAC_ACCOUNT_DATA_TOO_SMALL_AT_NOTE: u32 = 10_000 + 100 + 10;

#[derive(Clone, Copy)]
enum SmallResize {
    Handler,
    NaclacFramework,
    Runtime,
}

struct Implementation {
    key: &'static str,
    framework: &'static str,
    runtime: &'static str,
    layout: &'static str,
    so: &'static str,
    program_id: &'static str,
    small_resize: SmallResize,
    /// Whether the framework has a `Migration` account type, which `migrate_note` measures.
    has_migration: bool,
}

const IMPLEMENTATIONS: [Implementation; 8] = [
    Implementation {
        key: "naclac-pinocchio-bytemuck",
        framework: "naclac",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "naclac/target/deploy/treasury.so",
        program_id: "2bfcZfVHyYj2ifpRj3UXtutcV15FXYrgZUaY7x52pDwv",
        small_resize: SmallResize::NaclacFramework,
        has_migration: true,
    },
    Implementation {
        key: "naclac-pinocchio-wincode",
        framework: "naclac",
        runtime: "pinocchio",
        layout: "wincode",
        so: "naclac/target/deploy/treasury_wincode_pinocchio.so",
        program_id: "2RwdRpkAspLvMXSs2me1BnbHWLerUuvR9i11TuUfT8XF",
        small_resize: SmallResize::NaclacFramework,
        has_migration: true,
    },
    Implementation {
        key: "naclac-solana-bytemuck",
        framework: "naclac",
        runtime: "solana",
        layout: "bytemuck",
        so: "naclac/target/deploy/treasury_zc.so",
        program_id: "3377S5KVHgDPDr57MdjSHeRdEmfp7ho8mQLKaXvViGrM",
        small_resize: SmallResize::NaclacFramework,
        has_migration: true,
    },
    Implementation {
        key: "naclac-solana-wincode",
        framework: "naclac",
        runtime: "solana",
        layout: "wincode",
        so: "naclac/target/deploy/treasury_wincode.so",
        program_id: "DDmzYuMpywidtCzyfR8PVjEvR4jeNKGpBjGHE419kKPZ",
        small_resize: SmallResize::NaclacFramework,
        has_migration: true,
    },
    Implementation {
        key: "naclac-solana-borsh",
        framework: "naclac",
        runtime: "solana",
        layout: "borsh",
        so: "naclac/target/deploy/treasury_borsh.so",
        program_id: "BKPVSL9FUrPfdEzdiXQxyzgS46ktA1YYGVo52o3g2k1",
        small_resize: SmallResize::NaclacFramework,
        has_migration: true,
    },
    Implementation {
        key: "anchor-v1-solana-borsh",
        framework: "anchor-v1",
        runtime: "solana",
        layout: "borsh",
        so: "anchor-v1/target/deploy/treasury.so",
        program_id: "B7ihZyoXZ1fwAY3TugkiFJ6SXkzJwMuQrxrekBaSmn32",
        small_resize: SmallResize::Handler,
        has_migration: true,
    },
    Implementation {
        key: "anchor-v2-pinocchio-bytemuck",
        framework: "anchor-v2",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "anchor-v2/target/deploy/treasury.so",
        program_id: "88888888888888888888888888888888888888888888",
        small_resize: SmallResize::Runtime,
        has_migration: false,
    },
    Implementation {
        key: "quasar-pinocchio-bytemuck",
        framework: "quasar",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "quasar/target/deploy/treasury.so",
        program_id: "1ydC12qjHawYJbjkRyz4jBwd2MAVYngKCnhT8DBsH8K",
        small_resize: SmallResize::Runtime,
        has_migration: true,
    },
];

#[derive(Default, Serialize)]
struct ComputeUnits {
    create_treasury: u64,
    add_member: u64,
    remove_member: u64,
    set_status: u64,
    deposit: u64,
    propose: u64,
    approve: u64,
    execute: u64,
    close_proposal: u64,
    init_note: u64,
    resize_note: u64,
    merge_notes: u64,
    /// Absent for a framework without a `Migration` account type.
    #[serde(skip_serializing_if = "Option::is_none")]
    migrate_note: Option<u64>,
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

struct World {
    key: &'static str,
    framework: &'static str,
    program_id: Address,
    admin: Keypair,
    admin2: Keypair,
    outsider: Keypair,
    members: Vec<Keypair>,
    recipient: Address,
    treasury: Address,
    vault: Address,
    vault_bump: u8,
    small_resize: SmallResize,
}

struct ProposeAccounts {
    proposer: Address,
    treasury: Address,
    proposal: Address,
    note: Option<Address>,
}

struct ProposeArgs {
    id: u64,
    recipient: Address,
    amount: u64,
    deadline: i64,
}

struct ExecuteAccounts {
    executor: Address,
    treasury: Address,
    proposal: Address,
    vault: Address,
    recipient: Address,
}

fn pda(program_id: &Address, seeds: &[&[u8]]) -> (Address, u8) {
    Address::find_program_address(seeds, program_id)
}

fn treasury_pda(program_id: &Address, admin: &Address) -> (Address, u8) {
    pda(program_id, &[b"treasury", admin.as_ref()])
}

fn vault_pda(program_id: &Address, treasury: &Address) -> (Address, u8) {
    pda(program_id, &[b"vault", treasury.as_ref()])
}

fn proposal_pda(program_id: &Address, treasury: &Address, id: u64) -> Address {
    pda(
        program_id,
        &[b"proposal", treasury.as_ref(), &id.to_le_bytes()],
    )
    .0
}

fn note_pda(program_id: &Address, authority: &Address, id: u64) -> (Address, u8) {
    pda(
        program_id,
        &[b"note", authority.as_ref(), &id.to_le_bytes()],
    )
}

fn event_authority(program_id: &Address) -> Address {
    pda(program_id, &[b"__event_authority"]).0
}

fn rent_minimum(svm: &LiteSVM, size: u64) -> u64 {
    svm.get_sysvar::<Rent>().minimum_balance(size as usize)
}

fn signer_w(address: Address) -> AccountMeta {
    AccountMeta::new(address, true)
}

fn signer_r(address: Address) -> AccountMeta {
    AccountMeta::new_readonly(address, true)
}

fn writable(address: Address) -> AccountMeta {
    AccountMeta::new(address, false)
}

fn readonly(address: Address) -> AccountMeta {
    AccountMeta::new_readonly(address, false)
}

fn instruction(
    program_id: Address,
    discriminator: [u8; 8],
    arguments: &[&[u8]],
    accounts: Vec<AccountMeta>,
) -> Instruction {
    let mut data = discriminator.to_vec();
    for argument in arguments {
        data.extend_from_slice(argument);
    }
    Instruction {
        program_id,
        accounts,
        data,
    }
}

fn send(svm: &mut LiteSVM, instruction: Instruction, payer: &Keypair, extra: &[&Keypair]) -> TxResult {
    svm.expire_blockhash();
    let message = Message::new_with_blockhash(
        &[instruction],
        Some(&payer.pubkey()),
        &svm.latest_blockhash(),
    );
    let mut signers = vec![payer];
    signers.extend_from_slice(extra);
    let transaction = VersionedTransaction::try_new(VersionedMessage::Legacy(message), &signers)
        .unwrap_or_else(|_| panic!("could not sign the transaction"));
    svm.send_transaction(transaction).map_err(Box::new)
}

fn balance(svm: &LiteSVM, address: &Address) -> u64 {
    svm.get_account(address).map_or(0, |account| account.lamports)
}

fn is_open(svm: &LiteSVM, address: &Address) -> bool {
    svm.get_account(address)
        .is_some_and(|account| account.lamports > 0)
}

fn ok(world: &World, what: &str, result: TxResult) -> TransactionMetadata {
    result.unwrap_or_else(|failed| panic!("{}: {what} failed with {:?}", world.key, failed.err))
}

fn expect_custom(world: &World, what: &str, result: TxResult, code: u32) {
    let expected = TransactionError::InstructionError(0, InstructionError::Custom(code));
    match result {
        Ok(_) => panic!("{}: {what} succeeded, expected custom error {code}", world.key),
        Err(failed) => assert!(
            failed.err == expected,
            "{}: {what} failed with {:?}, expected custom error {code}",
            world.key,
            failed.err
        ),
    }
}

fn expect_instruction_error(world: &World, what: &str, result: TxResult, error: InstructionError) {
    let expected = TransactionError::InstructionError(0, error);
    match result {
        Ok(_) => panic!("{}: {what} succeeded, expected {expected:?}", world.key),
        Err(failed) => assert!(
            failed.err == expected,
            "{}: {what} failed with {:?}, expected {expected:?}",
            world.key,
            failed.err
        ),
    }
}

/// The error each framework's own checks produce for a rejected case, in the
/// order Naclac, Anchor v1, Anchor v2, Quasar. Naclac's codes are the same in
/// all five of its variants. A case without an entry here panics, so a new
/// rejection case cannot go unpinned.
fn pinned_framework_error(framework: &str, what: &str) -> InstructionError {
    use InstructionError::{
        AccountAlreadyInitialized, AccountBorrowFailed, Custom, InvalidArgument,
        InvalidInstructionData, InvalidSeeds, MissingRequiredSignature,
    };
    let [naclac, anchor_v1, anchor_v2, quasar] = match what {
        "create_treasury with a wrong vault bump" => {
            [Custom(10206), Custom(2006), InvalidSeeds, InvalidSeeds]
        }
        "create_treasury twice" => [
            Custom(10114),
            Custom(0),
            Custom(0),
            AccountAlreadyInitialized,
        ],
        "propose with an id that already exists" => [
            Custom(10214),
            Custom(0),
            Custom(0),
            AccountAlreadyInitialized,
        ],
        "init_note twice" => [
            Custom(10114),
            Custom(0),
            Custom(0),
            AccountAlreadyInitialized,
        ],
        "add_member by an admin who does not own the treasury"
        | "remove_member by an admin who does not own the treasury"
        | "set_status by an admin who does not own the treasury"
        | "approve with another treasury"
        | "close_proposal by another member"
        | "resize_note by another member"
        | "merge_notes by another member"
        | "migrate_note by another member" => {
            [Custom(10121), Custom(2001), Custom(2012), Custom(3005)]
        }
        "add_member without the admin signature" | "set_status without the admin signature" => [
            Custom(10002),
            Custom(3010),
            MissingRequiredSignature,
            MissingRequiredSignature,
        ],
        "set_status with an invalid status" => [
            Custom(10012),
            Custom(102),
            InvalidInstructionData,
            InvalidInstructionData,
        ],
        "deposit into the wrong vault" => {
            [Custom(10206), Custom(2006), InvalidSeeds, Custom(3002)]
        }
        "execute with a recipient that is not the proposal's" => {
            [Custom(10221), Custom(2001), Custom(2012), Custom(3005)]
        }
        "execute with the vault as the recipient" => [
            Custom(10325),
            Custom(2040),
            InvalidArgument,
            AccountBorrowFailed,
        ],
        "merge_notes of a note into itself" => [
            Custom(10125),
            Custom(2040),
            AccountBorrowFailed,
            AccountBorrowFailed,
        ],
        _ => panic!("no framework error is pinned for \"{what}\""),
    };
    match framework {
        "naclac" => naclac,
        "anchor-v1" => anchor_v1,
        "anchor-v2" => anchor_v2,
        "quasar" => quasar,
        _ => panic!("no framework errors are pinned for \"{framework}\""),
    }
}

fn expect_framework_error(world: &World, what: &str, result: TxResult) {
    expect_instruction_error(
        world,
        what,
        result,
        pinned_framework_error(world.framework, what),
    );
}

fn single_event(world: &World, meta: &TransactionMetadata, expected: &[u8]) {
    let mut payloads = meta
        .logs
        .iter()
        .filter_map(|line| line.strip_prefix("Program data: "));
    let payload = payloads
        .next()
        .unwrap_or_else(|| panic!("{}: no event was logged", world.key));
    assert!(
        payloads.next().is_none(),
        "{}: more than one event was logged",
        world.key
    );
    let decoded = STANDARD
        .decode(payload)
        .unwrap_or_else(|_| panic!("{}: the event log is not one base64 value", world.key));
    assert!(
        decoded == expected,
        "{}: the event is {decoded:?}, expected {expected:?}",
        world.key
    );
}

fn cpi_event(world: &World, meta: &TransactionMetadata, suffix: &[u8]) {
    let matching = meta
        .inner_instructions
        .iter()
        .flatten()
        .filter(|inner| inner.instruction.data.ends_with(suffix))
        .count();
    assert!(
        matching == 1,
        "{}: {matching} inner instructions end with the event, expected 1",
        world.key
    );
}

fn payload(discriminator: [u8; 8], parts: &[&[u8]]) -> Vec<u8> {
    let mut bytes = discriminator.to_vec();
    for part in parts {
        bytes.extend_from_slice(part);
    }
    bytes
}

fn ix_create_treasury(world: &World, admin: &Keypair, vault_bump: u8, threshold: u8) -> Instruction {
    let (treasury, _) = treasury_pda(&world.program_id, &admin.pubkey());
    let (vault, _) = vault_pda(&world.program_id, &treasury);
    instruction(
        world.program_id,
        DISC_CREATE_TREASURY,
        &[&[vault_bump], &[threshold]],
        vec![
            signer_w(admin.pubkey()),
            writable(treasury),
            readonly(vault),
            readonly(Address::default()),
        ],
    )
}

fn ix_member(world: &World, discriminator: [u8; 8], admin: &Address, signs: bool, member: &Address) -> Instruction {
    let admin_meta = if signs {
        signer_r(*admin)
    } else {
        readonly(*admin)
    };
    instruction(
        world.program_id,
        discriminator,
        &[member.as_ref()],
        vec![admin_meta, writable(world.treasury)],
    )
}

fn ix_set_status(world: &World, admin: &Address, signs: bool, status: u8) -> Instruction {
    let admin_meta = if signs {
        signer_r(*admin)
    } else {
        readonly(*admin)
    };
    instruction(
        world.program_id,
        DISC_SET_STATUS,
        &[&[status]],
        vec![admin_meta, writable(world.treasury)],
    )
}

fn ix_deposit(world: &World, depositor: &Address, vault: &Address, amount: u64) -> Instruction {
    instruction(
        world.program_id,
        DISC_DEPOSIT,
        &[&amount.to_le_bytes()],
        vec![
            signer_w(*depositor),
            writable(world.treasury),
            writable(*vault),
            readonly(Address::default()),
        ],
    )
}

fn ix_propose(world: &World, accounts: &ProposeAccounts, args: &ProposeArgs) -> Instruction {
    let note = accounts
        .note
        .map_or_else(|| readonly(world.program_id), writable);
    instruction(
        world.program_id,
        DISC_PROPOSE,
        &[
            &args.id.to_le_bytes(),
            args.recipient.as_ref(),
            &args.amount.to_le_bytes(),
            &args.deadline.to_le_bytes(),
        ],
        vec![
            signer_w(accounts.proposer),
            writable(accounts.treasury),
            writable(accounts.proposal),
            note,
            readonly(Address::default()),
        ],
    )
}

fn ix_approve(world: &World, treasury: &Address, proposal: &Address, approvers: &[(Address, bool)]) -> Instruction {
    let mut accounts = vec![readonly(*treasury), writable(*proposal)];
    for (approver, signs) in approvers {
        accounts.push(if *signs {
            signer_r(*approver)
        } else {
            readonly(*approver)
        });
    }
    instruction(world.program_id, DISC_APPROVE, &[], accounts)
}

fn ix_execute(world: &World, accounts: &ExecuteAccounts) -> Instruction {
    instruction(
        world.program_id,
        DISC_EXECUTE,
        &[],
        vec![
            signer_r(accounts.executor),
            writable(accounts.treasury),
            writable(accounts.proposal),
            writable(accounts.vault),
            writable(accounts.recipient),
            readonly(Address::default()),
            readonly(event_authority(&world.program_id)),
            readonly(world.program_id),
        ],
    )
}

fn ix_close_proposal(world: &World, proposer: &Address, proposal: &Address) -> Instruction {
    instruction(
        world.program_id,
        DISC_CLOSE_PROPOSAL,
        &[],
        vec![signer_w(*proposer), writable(*proposal)],
    )
}

fn ix_init_note(world: &World, authority: &Address, note: &Address, id: u64) -> Instruction {
    instruction(
        world.program_id,
        DISC_INIT_NOTE,
        &[&id.to_le_bytes()],
        vec![
            signer_w(*authority),
            writable(*note),
            readonly(Address::default()),
        ],
    )
}

fn ix_resize_note(world: &World, authority: &Address, note: &Address, new_space: u64) -> Instruction {
    instruction(
        world.program_id,
        DISC_RESIZE_NOTE,
        &[&new_space.to_le_bytes()],
        vec![
            signer_w(*authority),
            writable(*note),
            readonly(Address::default()),
        ],
    )
}

fn ix_merge_notes(world: &World, authority: &Address, from: &Address, to: &Address, amount: u64) -> Instruction {
    instruction(
        world.program_id,
        DISC_MERGE_NOTES,
        &[&amount.to_le_bytes()],
        vec![signer_r(*authority), writable(*from), writable(*to)],
    )
}

fn ix_migrate_note(world: &World, authority: &Address, note: &Address) -> Instruction {
    instruction(
        world.program_id,
        DISC_MIGRATE_NOTE,
        &[&NOTE_LIMIT.to_le_bytes()],
        vec![
            signer_w(*authority),
            writable(*note),
            readonly(Address::default()),
        ],
    )
}

fn grind_admin(key: &str, program_id: &Address) -> Keypair {
    (0..MAX_GRIND_ATTEMPTS)
        .map(|_| Keypair::new())
        .find(|admin| {
            let (treasury, treasury_bump) = treasury_pda(program_id, &admin.pubkey());
            let (_, vault_bump) = vault_pda(program_id, &treasury);
            let proposal_bump = pda(
                program_id,
                &[b"proposal", treasury.as_ref(), &ID_MAIN.to_le_bytes()],
            )
            .1;
            treasury_bump == CANONICAL_BUMP
                && vault_bump == CANONICAL_BUMP
                && proposal_bump == CANONICAL_BUMP
        })
        .unwrap_or_else(|| panic!("{key}: no admin with canonical bump {CANONICAL_BUMP} found"))
}

fn grind_noted_member(key: &str, program_id: &Address) -> Keypair {
    (0..MAX_GRIND_ATTEMPTS)
        .map(|_| Keypair::new())
        .find(|member| note_pda(program_id, &member.pubkey(), ID_MAIN).1 == CANONICAL_BUMP)
        .unwrap_or_else(|| panic!("{key}: no member with canonical note bump {CANONICAL_BUMP} found"))
}

fn set_clock(svm: &mut LiteSVM, unix_timestamp: i64) {
    svm.set_sysvar(&Clock {
        unix_timestamp,
        ..Clock::default()
    });
}

fn stage_create_treasury(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let admin = &world.admin;
    expect_custom(
        world,
        "create_treasury with threshold 0",
        send(svm, ix_create_treasury(world, admin, world.vault_bump, 0), admin, &[]),
        ERR_INVALID_THRESHOLD,
    );
    expect_custom(
        world,
        "create_treasury with threshold 6",
        send(svm, ix_create_treasury(world, admin, world.vault_bump, 6), admin, &[]),
        ERR_INVALID_THRESHOLD,
    );
    expect_framework_error(
        world,
        "create_treasury with a wrong vault bump",
        send(svm, ix_create_treasury(world, admin, 254, THRESHOLD), admin, &[]),
    );

    let meta = ok(
        world,
        "create_treasury",
        send(svm, ix_create_treasury(world, admin, world.vault_bump, THRESHOLD), admin, &[]),
    );
    units.create_treasury = meta.compute_units_consumed;
    single_event(
        world,
        &meta,
        &payload(
            DISC_EVENT_CREATED,
            &[admin.pubkey().as_ref(), &[THRESHOLD]],
        ),
    );
    assert!(
        svm.get_account(&world.treasury)
            .is_some_and(|account| account.owner == world.program_id),
        "{}: the treasury is not owned by the program",
        world.key
    );
    assert!(
        !is_open(svm, &world.vault),
        "{}: create_treasury created the vault",
        world.key
    );
    expect_framework_error(
        world,
        "create_treasury twice",
        send(svm, ix_create_treasury(world, admin, world.vault_bump, THRESHOLD), admin, &[]),
    );

    let admin2 = &world.admin2;
    let (_, vault_bump2) = {
        let (treasury2, _) = treasury_pda(&world.program_id, &admin2.pubkey());
        vault_pda(&world.program_id, &treasury2)
    };
    ok(
        world,
        "create_treasury for the second admin",
        send(svm, ix_create_treasury(world, admin2, vault_bump2, 1), admin2, &[]),
    );
}

fn stage_members(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let admin = &world.admin;
    let [m1, m2, m3, m4, m5, m6] = [0, 1, 2, 3, 4, 5].map(|index| world.members[index].pubkey());

    expect_framework_error(
        world,
        "add_member by an admin who does not own the treasury",
        send(
            svm,
            ix_member(world, DISC_ADD_MEMBER, &world.admin2.pubkey(), true, &m1),
            &world.admin2,
            &[],
        ),
    );
    expect_framework_error(
        world,
        "add_member without the admin signature",
        send(
            svm,
            ix_member(world, DISC_ADD_MEMBER, &admin.pubkey(), false, &m1),
            &world.outsider,
            &[],
        ),
    );

    let meta = ok(
        world,
        "add_member",
        send(svm, ix_member(world, DISC_ADD_MEMBER, &admin.pubkey(), true, &m1), admin, &[]),
    );
    units.add_member = meta.compute_units_consumed;
    expect_custom(
        world,
        "add_member of an existing member",
        send(svm, ix_member(world, DISC_ADD_MEMBER, &admin.pubkey(), true, &m1), admin, &[]),
        ERR_ALREADY_MEMBER,
    );
    for member in [m2, m3, m4, m5] {
        ok(
            world,
            "add_member",
            send(svm, ix_member(world, DISC_ADD_MEMBER, &admin.pubkey(), true, &member), admin, &[]),
        );
    }
    expect_custom(
        world,
        "add_member past the limit",
        send(svm, ix_member(world, DISC_ADD_MEMBER, &admin.pubkey(), true, &m6), admin, &[]),
        ERR_MEMBERS_FULL,
    );

    expect_custom(
        world,
        "remove_member of a non-member",
        send(svm, ix_member(world, DISC_REMOVE_MEMBER, &admin.pubkey(), true, &m6), admin, &[]),
        ERR_NOT_A_MEMBER,
    );
    expect_framework_error(
        world,
        "remove_member by an admin who does not own the treasury",
        send(
            svm,
            ix_member(world, DISC_REMOVE_MEMBER, &world.admin2.pubkey(), true, &m5),
            &world.admin2,
            &[],
        ),
    );
    let meta = ok(
        world,
        "remove_member",
        send(svm, ix_member(world, DISC_REMOVE_MEMBER, &admin.pubkey(), true, &m5), admin, &[]),
    );
    units.remove_member = meta.compute_units_consumed;
    ok(
        world,
        "remove_member",
        send(svm, ix_member(world, DISC_REMOVE_MEMBER, &admin.pubkey(), true, &m4), admin, &[]),
    );
    ok(
        world,
        "remove_member down to the threshold",
        send(svm, ix_member(world, DISC_REMOVE_MEMBER, &admin.pubkey(), true, &m3), admin, &[]),
    );
    expect_custom(
        world,
        "remove_member below the threshold",
        send(svm, ix_member(world, DISC_REMOVE_MEMBER, &admin.pubkey(), true, &m2), admin, &[]),
        ERR_BELOW_THRESHOLD,
    );
    ok(
        world,
        "add_member after a removal",
        send(svm, ix_member(world, DISC_ADD_MEMBER, &admin.pubkey(), true, &m3), admin, &[]),
    );
}

fn stage_status(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let admin = &world.admin;
    expect_framework_error(
        world,
        "set_status with an invalid status",
        send(svm, ix_set_status(world, &admin.pubkey(), true, 2), admin, &[]),
    );
    expect_custom(
        world,
        "set_status to the current status",
        send(svm, ix_set_status(world, &admin.pubkey(), true, 0), admin, &[]),
        ERR_SAME_STATUS,
    );
    expect_framework_error(
        world,
        "set_status by an admin who does not own the treasury",
        send(
            svm,
            ix_set_status(world, &world.admin2.pubkey(), true, 1),
            &world.admin2,
            &[],
        ),
    );
    expect_framework_error(
        world,
        "set_status without the admin signature",
        send(
            svm,
            ix_set_status(world, &admin.pubkey(), false, 1),
            &world.outsider,
            &[],
        ),
    );
    let meta = ok(
        world,
        "set_status",
        send(svm, ix_set_status(world, &admin.pubkey(), true, 1), admin, &[]),
    );
    units.set_status = meta.compute_units_consumed;
}

fn stage_deposit(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let depositor = &world.members[0];
    let address = depositor.pubkey();
    expect_custom(
        world,
        "deposit while paused",
        send(svm, ix_deposit(world, &address, &world.vault, DEPOSIT_AMOUNT), depositor, &[]),
        ERR_PAUSED,
    );
    ok(
        world,
        "set_status back to active",
        send(svm, ix_set_status(world, &world.admin.pubkey(), true, 0), &world.admin, &[]),
    );
    expect_custom(
        world,
        "deposit of zero",
        send(svm, ix_deposit(world, &address, &world.vault, 0), depositor, &[]),
        ERR_ZERO_AMOUNT,
    );
    let wrong_vault = vault_pda(&world.program_id, &world.admin2.pubkey()).0;
    expect_framework_error(
        world,
        "deposit into the wrong vault",
        send(svm, ix_deposit(world, &address, &wrong_vault, DEPOSIT_AMOUNT), depositor, &[]),
    );

    let meta = ok(
        world,
        "deposit",
        send(svm, ix_deposit(world, &address, &world.vault, DEPOSIT_AMOUNT), depositor, &[]),
    );
    units.deposit = meta.compute_units_consumed;
    single_event(
        world,
        &meta,
        &payload(
            DISC_EVENT_DEPOSITED,
            &[address.as_ref(), &DEPOSIT_AMOUNT.to_le_bytes()],
        ),
    );
    assert!(
        balance(svm, &world.vault) == DEPOSIT_AMOUNT,
        "{}: the vault does not hold the deposit",
        world.key
    );
}

fn stage_propose(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let proposer = &world.members[0];
    let other = &world.members[1];
    let deadline = CLOCK_START + 1_000;
    let proposal_of = |id: u64| proposal_pda(&world.program_id, &world.treasury, id);
    let accounts = |who: &Keypair, id: u64, note: Option<Address>| ProposeAccounts {
        proposer: who.pubkey(),
        treasury: world.treasury,
        proposal: proposal_of(id),
        note,
    };
    let args = |id: u64, recipient: Address, amount: u64, deadline: i64| ProposeArgs {
        id,
        recipient,
        amount,
        deadline,
    };

    expect_custom(
        world,
        "propose by a non-member",
        send(
            svm,
            ix_propose(world, &accounts(&world.outsider, ID_MAIN, None), &args(ID_MAIN, world.recipient, PAYOUT_AMOUNT, deadline)),
            &world.outsider,
            &[],
        ),
        ERR_NOT_A_MEMBER,
    );
    expect_custom(
        world,
        "propose with a wrong id",
        send(
            svm,
            ix_propose(world, &accounts(proposer, 7, None), &args(7, world.recipient, PAYOUT_AMOUNT, deadline)),
            proposer,
            &[],
        ),
        ERR_INVALID_PROPOSAL_ID,
    );
    expect_custom(
        world,
        "propose of zero",
        send(
            svm,
            ix_propose(world, &accounts(proposer, ID_MAIN, None), &args(ID_MAIN, world.recipient, 0, deadline)),
            proposer,
            &[],
        ),
        ERR_ZERO_AMOUNT,
    );
    expect_custom(
        world,
        "propose with a deadline in the past",
        send(
            svm,
            ix_propose(world, &accounts(proposer, ID_MAIN, None), &args(ID_MAIN, world.recipient, PAYOUT_AMOUNT, CLOCK_START - 1)),
            proposer,
            &[],
        ),
        ERR_DEADLINE_PASSED,
    );
    ok(
        world,
        "set_status to paused",
        send(svm, ix_set_status(world, &world.admin.pubkey(), true, 1), &world.admin, &[]),
    );
    expect_custom(
        world,
        "propose while paused",
        send(
            svm,
            ix_propose(world, &accounts(proposer, ID_MAIN, None), &args(ID_MAIN, world.recipient, PAYOUT_AMOUNT, deadline)),
            proposer,
            &[],
        ),
        ERR_PAUSED,
    );
    ok(
        world,
        "set_status back to active",
        send(svm, ix_set_status(world, &world.admin.pubkey(), true, 0), &world.admin, &[]),
    );

    let meta = ok(
        world,
        "propose",
        send(
            svm,
            ix_propose(world, &accounts(proposer, ID_MAIN, None), &args(ID_MAIN, world.recipient, PAYOUT_AMOUNT, deadline)),
            proposer,
            &[],
        ),
    );
    units.propose = meta.compute_units_consumed;
    expect_framework_error(
        world,
        "propose with an id that already exists",
        send(
            svm,
            ix_propose(world, &accounts(proposer, ID_MAIN, None), &args(ID_MAIN, world.recipient, PAYOUT_AMOUNT, deadline)),
            proposer,
            &[],
        ),
    );

    let note = note_pda(&world.program_id, &proposer.pubkey(), ID_MAIN).0;
    let meta = ok(
        world,
        "init_note",
        send(svm, ix_init_note(world, &proposer.pubkey(), &note, ID_MAIN), proposer, &[]),
    );
    units.init_note = meta.compute_units_consumed;
    expect_framework_error(
        world,
        "init_note twice",
        send(svm, ix_init_note(world, &proposer.pubkey(), &note, ID_MAIN), proposer, &[]),
    );
    assert!(
        svm.get_account(&note)
            .is_some_and(|account| account.data.len() as u64 == NOTE_SIZE),
        "{}: a note is not {NOTE_SIZE} bytes",
        world.key
    );

    ok(
        world,
        "propose with a note",
        send(
            svm,
            ix_propose(world, &accounts(proposer, ID_WITH_NOTE, Some(note)), &args(ID_WITH_NOTE, world.recipient, SMALL_AMOUNT, deadline)),
            proposer,
            &[],
        ),
    );
    expect_custom(
        world,
        "propose with another member's note",
        send(
            svm,
            ix_propose(world, &accounts(other, ID_TO_VAULT, Some(note)), &args(ID_TO_VAULT, world.recipient, SMALL_AMOUNT, deadline)),
            other,
            &[],
        ),
        ERR_NOT_NOTE_AUTHORITY,
    );

    for (id, recipient, amount, deadline) in [
        (ID_TO_VAULT, world.vault, SMALL_AMOUNT, deadline),
        (ID_HUGE, world.recipient, HUGE_AMOUNT, deadline),
        (ID_STALE, world.recipient, SMALL_AMOUNT, deadline),
        (ID_EXPIRING, world.recipient, SMALL_AMOUNT, CLOCK_START + 50),
    ] {
        ok(
            world,
            "propose",
            send(
                svm,
                ix_propose(world, &accounts(proposer, id, None), &args(id, recipient, amount, deadline)),
                proposer,
                &[],
            ),
        );
    }
}

fn stage_approve(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let [m1, m2, m3] = [0, 1, 2].map(|index| &world.members[index]);
    let proposal_of = |id: u64| proposal_pda(&world.program_id, &world.treasury, id);
    let main = proposal_of(ID_MAIN);

    expect_instruction_error(
        world,
        "approve by an account that did not sign",
        send(
            svm,
            ix_approve(world, &world.treasury, &main, &[(m1.pubkey(), false)]),
            m2,
            &[],
        ),
        InstructionError::MissingRequiredSignature,
    );
    expect_custom(
        world,
        "approve by a non-member",
        send(
            svm,
            ix_approve(world, &world.treasury, &main, &[(world.outsider.pubkey(), true)]),
            &world.outsider,
            &[],
        ),
        ERR_NOT_A_MEMBER,
    );
    let other_treasury = treasury_pda(&world.program_id, &world.admin2.pubkey()).0;
    expect_framework_error(
        world,
        "approve with another treasury",
        send(
            svm,
            ix_approve(world, &other_treasury, &main, &[(m1.pubkey(), true)]),
            m1,
            &[],
        ),
    );

    let meta = ok(
        world,
        "approve",
        send(
            svm,
            ix_approve(world, &world.treasury, &main, &[(m1.pubkey(), true), (m2.pubkey(), true)]),
            m1,
            &[m2],
        ),
    );
    units.approve = meta.compute_units_consumed;
    expect_custom(
        world,
        "approve twice",
        send(
            svm,
            ix_approve(world, &world.treasury, &main, &[(m1.pubkey(), true)]),
            m1,
            &[],
        ),
        ERR_ALREADY_APPROVED,
    );

    for id in [ID_TO_VAULT, ID_HUGE, ID_EXPIRING] {
        ok(
            world,
            "approve",
            send(
                svm,
                ix_approve(world, &world.treasury, &proposal_of(id), &[(m1.pubkey(), true), (m2.pubkey(), true)]),
                m1,
                &[m2],
            ),
        );
    }
    ok(
        world,
        "approve",
        send(
            svm,
            ix_approve(world, &world.treasury, &proposal_of(ID_STALE), &[(m2.pubkey(), true), (m3.pubkey(), true)]),
            m2,
            &[m3],
        ),
    );
}

fn stage_execute(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let [m1, m2, m3] = [0, 1, 2].map(|index| &world.members[index]);
    let proposal_of = |id: u64| proposal_pda(&world.program_id, &world.treasury, id);
    let accounts = |executor: &Keypair, id: u64, recipient: Address| ExecuteAccounts {
        executor: executor.pubkey(),
        treasury: world.treasury,
        proposal: proposal_of(id),
        vault: world.vault,
        recipient,
    };

    expect_custom(
        world,
        "execute by a non-member",
        send(
            svm,
            ix_execute(world, &accounts(&world.outsider, ID_MAIN, world.recipient)),
            &world.outsider,
            &[],
        ),
        ERR_NOT_A_MEMBER,
    );
    expect_framework_error(
        world,
        "execute with a recipient that is not the proposal's",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_MAIN, world.outsider.pubkey())),
            m3,
            &[],
        ),
    );
    expect_custom(
        world,
        "execute without approvals",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_WITH_NOTE, world.recipient)),
            m3,
            &[],
        ),
        ERR_NOT_ENOUGH_APPROVALS,
    );
    expect_framework_error(
        world,
        "execute with the vault as the recipient",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_TO_VAULT, world.vault)),
            m3,
            &[],
        ),
    );
    expect_custom(
        world,
        "execute beyond the deposits",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_HUGE, world.recipient)),
            m3,
            &[],
        ),
        ERR_INSUFFICIENT_FUNDS,
    );

    ok(
        world,
        "set_status to paused",
        send(svm, ix_set_status(world, &world.admin.pubkey(), true, 1), &world.admin, &[]),
    );
    expect_custom(
        world,
        "execute while paused",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_MAIN, world.recipient)),
            m3,
            &[],
        ),
        ERR_PAUSED,
    );
    ok(
        world,
        "set_status back to active",
        send(svm, ix_set_status(world, &world.admin.pubkey(), true, 0), &world.admin, &[]),
    );

    ok(
        world,
        "remove_member of an approver",
        send(
            svm,
            ix_member(world, DISC_REMOVE_MEMBER, &world.admin.pubkey(), true, &m3.pubkey()),
            &world.admin,
            &[],
        ),
    );
    expect_custom(
        world,
        "execute counting an approval by a removed member",
        send(
            svm,
            ix_execute(world, &accounts(m1, ID_STALE, world.recipient)),
            m1,
            &[],
        ),
        ERR_NOT_ENOUGH_APPROVALS,
    );
    expect_custom(
        world,
        "execute by a removed member",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_MAIN, world.recipient)),
            m3,
            &[],
        ),
        ERR_NOT_A_MEMBER,
    );
    ok(
        world,
        "add_member after a removal",
        send(
            svm,
            ix_member(world, DISC_ADD_MEMBER, &world.admin.pubkey(), true, &m3.pubkey()),
            &world.admin,
            &[],
        ),
    );

    set_clock(svm, CLOCK_START + 100);
    expect_custom(
        world,
        "execute after the deadline",
        send(
            svm,
            ix_execute(world, &accounts(m2, ID_EXPIRING, world.recipient)),
            m2,
            &[],
        ),
        ERR_DEADLINE_PASSED,
    );

    let vault_before = balance(svm, &world.vault);
    let recipient_before = balance(svm, &world.recipient);
    let meta = ok(
        world,
        "execute",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_MAIN, world.recipient)),
            m3,
            &[],
        ),
    );
    units.execute = meta.compute_units_consumed;
    let vault_after = balance(svm, &world.vault);
    assert!(
        vault_after == vault_before - PAYOUT_AMOUNT,
        "{}: execute did not take the amount from the vault",
        world.key
    );
    assert!(
        balance(svm, &world.recipient) == recipient_before + PAYOUT_AMOUNT,
        "{}: execute did not pay the recipient",
        world.key
    );
    assert!(
        meta.return_data.data == vault_after.to_le_bytes(),
        "{}: execute returned {:?}, expected the vault lamports {vault_after}",
        world.key,
        meta.return_data.data
    );
    cpi_event(
        world,
        &meta,
        &payload(
            DISC_EVENT_EXECUTED,
            &[
                &ID_MAIN.to_le_bytes(),
                &PAYOUT_AMOUNT.to_le_bytes(),
                world.recipient.as_ref(),
            ],
        ),
    );
    expect_custom(
        world,
        "execute twice",
        send(
            svm,
            ix_execute(world, &accounts(m3, ID_MAIN, world.recipient)),
            m3,
            &[],
        ),
        ERR_ALREADY_EXECUTED,
    );
}

fn stage_close_proposal(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let [m1, m2] = [0, 1].map(|index| &world.members[index]);
    let main = proposal_pda(&world.program_id, &world.treasury, ID_MAIN);
    let pending = proposal_pda(&world.program_id, &world.treasury, ID_WITH_NOTE);

    expect_custom(
        world,
        "close_proposal before execution",
        send(svm, ix_close_proposal(world, &m1.pubkey(), &pending), m1, &[]),
        ERR_NOT_EXECUTED,
    );
    expect_framework_error(
        world,
        "close_proposal by another member",
        send(svm, ix_close_proposal(world, &m2.pubkey(), &main), m2, &[]),
    );

    let proposal_lamports = balance(svm, &main);
    let proposer_before = balance(svm, &m1.pubkey());
    let meta = ok(
        world,
        "close_proposal",
        send(svm, ix_close_proposal(world, &m1.pubkey(), &main), m1, &[]),
    );
    units.close_proposal = meta.compute_units_consumed;
    assert!(
        !is_open(svm, &main),
        "{}: the proposal is still open after close_proposal",
        world.key
    );
    assert!(
        balance(svm, &m1.pubkey()) == proposer_before + proposal_lamports - meta.fee,
        "{}: close_proposal did not send the proposal lamports to the proposer",
        world.key
    );
}

fn stage_notes(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let [m1, m2] = [0, 1].map(|index| &world.members[index]);
    let first = note_pda(&world.program_id, &m1.pubkey(), ID_MAIN).0;
    let second = note_pda(&world.program_id, &m1.pubkey(), ID_WITH_NOTE).0;

    let too_small = send(svm, ix_resize_note(world, &m1.pubkey(), &first, NOTE_SIZE - 1), m1, &[]);
    match world.small_resize {
        SmallResize::Handler => expect_custom(
            world,
            "resize_note below the size of a note",
            too_small,
            ERR_INVALID_SPACE,
        ),
        SmallResize::NaclacFramework => expect_custom(
            world,
            "resize_note below the size of a note",
            too_small,
            ERR_NACLAC_ACCOUNT_DATA_TOO_SMALL_AT_NOTE,
        ),
        SmallResize::Runtime => expect_instruction_error(
            world,
            "resize_note below the size of a note",
            too_small,
            InstructionError::AccountDataTooSmall,
        ),
    }
    expect_framework_error(
        world,
        "resize_note by another member",
        send(svm, ix_resize_note(world, &m2.pubkey(), &first, RESIZED_NOTE_SIZE), m2, &[]),
    );

    let note_before = balance(svm, &first);
    let payer_before = balance(svm, &m1.pubkey());
    let meta = ok(
        world,
        "resize_note",
        send(svm, ix_resize_note(world, &m1.pubkey(), &first, RESIZED_NOTE_SIZE), m1, &[]),
    );
    units.resize_note = meta.compute_units_consumed;
    assert!(
        svm.get_account(&first)
            .is_some_and(|account| account.data.len() as u64 == RESIZED_NOTE_SIZE),
        "{}: resize_note did not change the data length to {RESIZED_NOTE_SIZE}",
        world.key
    );
    let note_after = balance(svm, &first);
    let expected_rent = rent_minimum(svm, RESIZED_NOTE_SIZE);
    assert!(
        note_after == expected_rent,
        "{}: the resized note holds {note_after} lamports, expected {expected_rent}",
        world.key
    );
    assert!(
        balance(svm, &m1.pubkey()) == payer_before - (note_after - note_before) - meta.fee,
        "{}: resize_note did not charge the authority exactly the rent difference",
        world.key
    );

    ok(
        world,
        "init_note",
        send(svm, ix_init_note(world, &m1.pubkey(), &second, ID_WITH_NOTE), m1, &[]),
    );
    expect_custom(
        world,
        "merge_notes beyond the count",
        send(svm, ix_merge_notes(world, &m1.pubkey(), &first, &second, 2), m1, &[]),
        ERR_INSUFFICIENT_COUNT,
    );
    expect_framework_error(
        world,
        "merge_notes of a note into itself",
        send(svm, ix_merge_notes(world, &m1.pubkey(), &first, &first, 1), m1, &[]),
    );
    expect_framework_error(
        world,
        "merge_notes by another member",
        send(svm, ix_merge_notes(world, &m2.pubkey(), &first, &second, 1), m2, &[]),
    );
    let meta = ok(
        world,
        "merge_notes",
        send(svm, ix_merge_notes(world, &m1.pubkey(), &first, &second, 1), m1, &[]),
    );
    units.merge_notes = meta.compute_units_consumed;
    expect_custom(
        world,
        "merge_notes from an emptied note",
        send(svm, ix_merge_notes(world, &m1.pubkey(), &first, &second, 1), m1, &[]),
        ERR_INSUFFICIENT_COUNT,
    );
    ok(
        world,
        "merge_notes back",
        send(svm, ix_merge_notes(world, &m1.pubkey(), &second, &first, 1), m1, &[]),
    );
    expect_custom(
        world,
        "merge_notes from the other emptied note",
        send(svm, ix_merge_notes(world, &m1.pubkey(), &second, &first, 1), m1, &[]),
        ERR_INSUFFICIENT_COUNT,
    );
}

/// Migrates the second note, which `stage_notes` leaves open at its original size.
fn stage_migrate(svm: &mut LiteSVM, world: &World, units: &mut ComputeUnits) {
    let [m1, m2] = [0, 1].map(|index| &world.members[index]);
    let note = note_pda(&world.program_id, &m1.pubkey(), ID_WITH_NOTE).0;
    expect_framework_error(
        world,
        "migrate_note by another member",
        send(svm, ix_migrate_note(world, &m2.pubkey(), &note), m2, &[]),
    );

    let note_before = balance(svm, &note);
    let payer_before = balance(svm, &m1.pubkey());
    let meta = ok(
        world,
        "migrate_note",
        send(svm, ix_migrate_note(world, &m1.pubkey(), &note), m1, &[]),
    );
    units.migrate_note = Some(meta.compute_units_consumed);
    assert!(
        svm.get_account(&note)
            .is_some_and(|account| account.data.len() as u64 == MIGRATED_NOTE_SIZE),
        "{}: migrate_note did not change the data length to {MIGRATED_NOTE_SIZE}",
        world.key
    );
    let note_after = balance(svm, &note);
    let expected_rent = rent_minimum(svm, MIGRATED_NOTE_SIZE);
    assert!(
        note_after == expected_rent,
        "{}: the migrated note holds {note_after} lamports, expected {expected_rent}",
        world.key
    );
    assert!(
        balance(svm, &m1.pubkey()) == payer_before - (note_after - note_before) - meta.fee,
        "{}: migrate_note did not charge the authority exactly the rent difference",
        world.key
    );

    let already_migrated = match world.framework {
        "naclac" => InstructionError::Custom(10122),
        "anchor-v1" => InstructionError::Custom(3002),
        "quasar" => InstructionError::InvalidAccountData,
        other => panic!("no migrate_note error is pinned for \"{other}\""),
    };
    expect_instruction_error(
        world,
        "migrate_note twice",
        send(svm, ix_migrate_note(world, &m1.pubkey(), &note), m1, &[]),
        already_migrated,
    );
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
    set_clock(&mut svm, CLOCK_START);

    let admin = grind_admin(key, &program_id);
    let first_member = grind_noted_member(key, &program_id);
    let mut members = vec![first_member];
    members.extend((0..5).map(|_| Keypair::new()));
    let (treasury, _) = treasury_pda(&program_id, &admin.pubkey());
    let (vault, vault_bump) = vault_pda(&program_id, &treasury);
    let world = World {
        key,
        framework: implementation.framework,
        program_id,
        admin,
        admin2: Keypair::new(),
        outsider: Keypair::new(),
        members,
        recipient: Keypair::new().pubkey(),
        treasury,
        vault,
        vault_bump,
        small_resize: implementation.small_resize,
    };
    for keypair in [&world.admin, &world.admin2, &world.outsider]
        .into_iter()
        .chain(world.members.iter())
    {
        svm.airdrop(&keypair.pubkey(), AIRDROP_LAMPORTS)
            .unwrap_or_else(|_| panic!("{key}: airdrop failed"));
    }

    let mut units = ComputeUnits::default();
    stage_create_treasury(&mut svm, &world, &mut units);
    stage_members(&mut svm, &world, &mut units);
    stage_status(&mut svm, &world, &mut units);
    stage_deposit(&mut svm, &world, &mut units);
    stage_propose(&mut svm, &world, &mut units);
    stage_approve(&mut svm, &world, &mut units);
    stage_execute(&mut svm, &world, &mut units);
    stage_close_proposal(&mut svm, &world, &mut units);
    stage_notes(&mut svm, &world, &mut units);
    if implementation.has_migration {
        stage_migrate(&mut svm, &world, &mut units);
    }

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
        compute_units: units,
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [directory, output] = arguments.as_slice() else {
        panic!("usage: treasury-harness <bench/treasury directory> <results.json>");
    };

    let mut implementations = Vec::new();
    let mut failed = Vec::new();
    for implementation in &IMPLEMENTATIONS {
        match std::panic::catch_unwind(|| measure(Path::new(directory), implementation)) {
            Ok(measured) => implementations.push(measured),
            Err(_) => failed.push(implementation.key),
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} implementations failed: {failed:?}",
        failed.len(),
        IMPLEMENTATIONS.len()
    );

    let json = serde_json::to_string_pretty(&Report { implementations })
        .unwrap_or_else(|_| panic!("could not serialize the results"));
    fs::write(output, json).unwrap_or_else(|_| panic!("could not write {output}"));
}
