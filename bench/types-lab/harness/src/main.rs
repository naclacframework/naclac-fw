//! Types lab benchmark harness. Loads each built types-lab program into
//! litesvm, checks that it behaves like every other implementation, by
//! behaviour (it never decodes an account), and writes the compute units of
//! each instruction, each instruction's cost above its group's baseline, and the
//! `.so` size to a results file.
//!
//! Usage: `types-lab-harness <bench/types-lab directory> <results.json>`

use {
    base64::{engine::general_purpose::STANDARD, Engine as _},
    litesvm::{
        types::{FailedTransactionMetadata, TransactionMetadata},
        LiteSVM,
    },
    serde::Serialize,
    sha2::{Digest, Sha256},
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_instruction_error::InstructionError,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    solana_transaction_error::TransactionError,
    std::{collections::BTreeMap, env, fs, path::Path},
};

type TxResult = Result<TransactionMetadata, Box<FailedTransactionMetadata>>;

const ERR_WRONG_VALUE: u32 = 6000;
const ERR_FULL: u32 = 6001;
const ERR_EMPTY: u32 = 6002;
const ERR_INVALID_TEXT: u32 = 6003;

const CANONICAL_BUMP: u8 = 255;
const MAX_GRIND_ATTEMPTS: usize = 4000;
const AIRDROP_LAMPORTS: u64 = 20_000_000_000;

const SEED_SCALARS: &[u8] = b"scalars";
const SEED_COLORS: &[u8] = b"colors";
const SEED_ACTIONS: &[u8] = b"actions";
const SEED_MAYBES: &[u8] = b"maybes";
const SEED_SCORES: &[u8] = b"scores";
const SEED_LABELS: &[u8] = b"labels";
const SEED_SLOTS: &[u8] = b"slots";

#[derive(Clone, Copy)]
struct Support {
    actions: bool,
    maybes: bool,
    labels: bool,
    array: bool,
}

struct Implementation {
    key: &'static str,
    framework: &'static str,
    runtime: &'static str,
    layout: &'static str,
    so: &'static str,
    program_id: &'static str,
    support: Support,
}

const NACLAC_SUPPORT: Support = Support {
    actions: true,
    maybes: true,
    labels: true,
    array: true,
};

const IMPLEMENTATIONS: [Implementation; 8] = [
    Implementation {
        key: "naclac-pinocchio-bytemuck",
        framework: "naclac",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "naclac/target/deploy/types_lab.so",
        program_id: "Ha1teBtSdkXgwNu7rkjjDFjG4nFwScPBzfVn3JceQzbo",
        support: NACLAC_SUPPORT,
    },
    Implementation {
        key: "naclac-pinocchio-wincode",
        framework: "naclac",
        runtime: "pinocchio",
        layout: "wincode",
        so: "naclac/target/deploy/types_lab_wincode_pinocchio.so",
        program_id: "FGLxbmUMw7cLuh9NKDsJDvPKuyR9Yo7gELC9nFFpYFsc",
        support: NACLAC_SUPPORT,
    },
    Implementation {
        key: "naclac-solana-bytemuck",
        framework: "naclac",
        runtime: "solana",
        layout: "bytemuck",
        so: "naclac/target/deploy/types_lab_zc.so",
        program_id: "4kVYTssh2kz26ZqjUuyGKkRGwWbUPkHXu2Gcvgo1quGz",
        support: NACLAC_SUPPORT,
    },
    Implementation {
        key: "naclac-solana-wincode",
        framework: "naclac",
        runtime: "solana",
        layout: "wincode",
        so: "naclac/target/deploy/types_lab_wincode.so",
        program_id: "HhW1Jeg9AhMJUVX1CJJprByCrJ7JzfdCCKmUYyh3giMJ",
        support: NACLAC_SUPPORT,
    },
    Implementation {
        key: "naclac-solana-borsh",
        framework: "naclac",
        runtime: "solana",
        layout: "borsh",
        so: "naclac/target/deploy/types_lab_borsh.so",
        program_id: "ChLvbV4jTgyx7vGvFuV6NRpLeAqg3EqXAe57T6DAAnq6",
        support: NACLAC_SUPPORT,
    },
    Implementation {
        key: "anchor-v1-solana-borsh",
        framework: "anchor-v1",
        runtime: "solana",
        layout: "borsh",
        so: "anchor-v1/target/deploy/types_lab.so",
        program_id: "CK4622topF59e2inXKaW1rw799FWXrd6WJM498vGMtY7",
        support: NACLAC_SUPPORT,
    },
    Implementation {
        key: "anchor-v2-pinocchio-bytemuck",
        framework: "anchor-v2",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "anchor-v2/target/deploy/types_lab.so",
        program_id: "88888888888888888888888888888888888888888888",
        support: Support {
            actions: false,
            maybes: false,
            labels: false,
            array: true,
        },
    },
    Implementation {
        key: "quasar-pinocchio-bytemuck",
        framework: "quasar",
        runtime: "pinocchio",
        layout: "bytemuck",
        so: "quasar/target/deploy/types_lab.so",
        program_id: "7KQWb3hj7kg4PvBZSovvMuTPfimcquFoMxNSrTMXezgh",
        support: Support {
            actions: false,
            maybes: true,
            labels: true,
            array: false,
        },
    },
];

#[derive(Serialize)]
struct Measured {
    key: &'static str,
    framework: &'static str,
    runtime: &'static str,
    layout: &'static str,
    program_id: &'static str,
    so_size_bytes: u64,
    compute_units: BTreeMap<&'static str, u64>,
    above_baseline: BTreeMap<&'static str, i64>,
}

#[derive(Serialize)]
struct Report {
    implementations: Vec<Measured>,
}

struct World {
    key: &'static str,
    framework: &'static str,
    program_id: Address,
    authority: Keypair,
    stranger: Keypair,
    support: Support,
}

struct Lab<'a> {
    svm: &'a mut LiteSVM,
    world: &'a World,
    units: BTreeMap<&'static str, u64>,
}

fn pda(program_id: &Address, seeds: &[&[u8]]) -> (Address, u8) {
    Address::find_program_address(seeds, program_id)
}

fn group_pda(program_id: &Address, seed: &[u8], authority: &Address) -> (Address, u8) {
    pda(program_id, &[seed, authority.as_ref()])
}

fn event_authority(program_id: &Address) -> Address {
    pda(program_id, &[b"__event_authority"]).0
}

fn discriminator(kind: &str, name: &str) -> [u8; 8] {
    let hash = Sha256::digest(format!("{kind}:{name}").as_bytes());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&hash[..8]);
    bytes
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
    world: &World,
    name: &str,
    arguments: &[&[u8]],
    accounts: Vec<AccountMeta>,
) -> Instruction {
    let mut data = discriminator("global", name).to_vec();
    for argument in arguments {
        data.extend_from_slice(argument);
    }
    Instruction {
        program_id: world.program_id,
        accounts,
        data,
    }
}

fn account_of(world: &World, seed: &[u8]) -> Address {
    group_pda(&world.program_id, seed, &world.authority.pubkey()).0
}

fn init_ix(world: &World, name: &str, seed: &[u8]) -> Instruction {
    instruction(
        world,
        name,
        &[],
        vec![
            signer_w(world.authority.pubkey()),
            writable(account_of(world, seed)),
            readonly(Address::default()),
        ],
    )
}

fn read_ix(world: &World, name: &str, seed: &[u8], arguments: &[&[u8]]) -> Instruction {
    instruction(
        world,
        name,
        arguments,
        vec![
            signer_r(world.authority.pubkey()),
            readonly(account_of(world, seed)),
        ],
    )
}

fn write_ix(world: &World, name: &str, seed: &[u8], arguments: &[&[u8]]) -> Instruction {
    instruction(
        world,
        name,
        arguments,
        vec![
            signer_r(world.authority.pubkey()),
            writable(account_of(world, seed)),
        ],
    )
}

fn send(
    svm: &mut LiteSVM,
    instruction: Instruction,
    payer: &Keypair,
    extra: &[&Keypair],
) -> TxResult {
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

fn event_bytes(name: &str, value: u64, key: &Address) -> Vec<u8> {
    let mut bytes = discriminator("event", name).to_vec();
    bytes.extend_from_slice(&value.to_le_bytes());
    bytes.extend_from_slice(key.as_ref());
    bytes
}

impl Lab<'_> {
    fn send(&mut self, instruction: Instruction) -> TxResult {
        send(self.svm, instruction, &self.world.authority, &[])
    }

    fn ok(&mut self, what: &str, instruction: Instruction) -> TransactionMetadata {
        let key = self.world.key;
        self.send(instruction)
            .unwrap_or_else(|failed| panic!("{key}: {what} failed with {:?}", failed.err))
    }

    fn run(&mut self, name: &'static str, instruction: Instruction) -> TransactionMetadata {
        let meta = self.ok(name, instruction);
        self.units.insert(name, meta.compute_units_consumed);
        meta
    }

    fn fails_with(&mut self, what: &str, instruction: Instruction, code: u32) {
        let key = self.world.key;
        let expected = TransactionError::InstructionError(0, InstructionError::Custom(code));
        match self.send(instruction) {
            Ok(_) => panic!("{key}: {what} succeeded, expected custom error {code}"),
            Err(failed) => assert!(
                failed.err == expected,
                "{key}: {what} failed with {:?}, expected custom error {code}",
                failed.err
            ),
        }
    }

    fn rejected(&mut self, what: &str, instruction: Instruction) {
        let result = self.send(instruction);
        self.observe(what, result);
    }

    fn rejected_by_stranger(&mut self, what: &str, instruction: Instruction) {
        let result = send(self.svm, instruction, &self.world.stranger, &[]);
        self.observe(what, result);
    }

    fn observe(&self, what: &str, result: TxResult) {
        let key = self.world.key;
        let expected = TransactionError::InstructionError(
            0,
            pinned_rejection(self.world.framework, what),
        );
        match result {
            Ok(_) => panic!("{key}: {what} succeeded, expected a rejection"),
            Err(failed) => assert!(
                failed.err == expected,
                "{key}: {what} failed with {:?}, expected {expected:?}",
                failed.err
            ),
        }
    }
}

/// The error each framework's own checks produce for a rejected case. A case
/// or framework without an entry panics, so a new rejection cannot go unpinned.
fn pinned_rejection(framework: &str, what: &str) -> InstructionError {
    use InstructionError::{
        AccountAlreadyInitialized, Custom, InvalidInstructionData, InvalidSeeds,
        MissingRequiredSignature,
    };
    match (what, framework) {
        ("init_scalars twice", "naclac") => Custom(10114),
        ("init_scalars twice", "anchor-v1" | "anchor-v2") => Custom(0),
        ("init_scalars twice", "quasar") => AccountAlreadyInitialized,
        ("set_u64 by an authority that does not own the account", "naclac") => Custom(10106),
        ("set_u64 by an authority that does not own the account", "anchor-v1") => Custom(2006),
        ("set_u64 by an authority that does not own the account", "anchor-v2") => InvalidSeeds,
        ("set_u64 by an authority that does not own the account", "quasar") => Custom(3002),
        ("set_u64 without the authority signature", "naclac") => Custom(10002),
        ("set_u64 without the authority signature", "anchor-v1") => Custom(3010),
        ("set_u64 without the authority signature", "anchor-v2" | "quasar") => {
            MissingRequiredSignature
        }
        ("set_color with a byte that names no color", "naclac") => Custom(10012),
        ("set_color with a byte that names no color", "anchor-v1") => Custom(102),
        ("set_color with a byte that names no color", "anchor-v2" | "quasar") => {
            InvalidInstructionData
        }
        ("set_action with a kind that names no action", "naclac") => Custom(10012),
        ("set_action with a kind that names no action", "anchor-v1") => InvalidInstructionData,
        _ => panic!("no rejection is pinned for \"{what}\" in {framework}"),
    }
}

fn grind_authority(key: &str, program_id: &Address, seeds: &[&[u8]]) -> Keypair {
    (0..MAX_GRIND_ATTEMPTS)
        .map(|_| Keypair::new())
        .find(|authority| {
            seeds
                .iter()
                .all(|seed| group_pda(program_id, seed, &authority.pubkey()).1 == CANONICAL_BUMP)
        })
        .unwrap_or_else(|| panic!("{key}: no authority with canonical bump {CANONICAL_BUMP} found"))
}

fn scalars(lab: &mut Lab) {
    let world = lab.world;
    let seed = SEED_SCALARS;
    let key = Address::new_from_array([9u8; 32]);
    let other = Address::new_from_array([8u8; 32]);

    lab.run("init_scalars", init_ix(world, "init_scalars", seed));
    lab.rejected("init_scalars twice", init_ix(world, "init_scalars", seed));
    lab.rejected_by_stranger(
        "set_u64 by an authority that does not own the account",
        instruction(
            world,
            "set_u64",
            &[&7u64.to_le_bytes()],
            vec![
                signer_r(world.stranger.pubkey()),
                writable(account_of(world, seed)),
            ],
        ),
    );
    lab.rejected_by_stranger(
        "set_u64 without the authority signature",
        instruction(
            world,
            "set_u64",
            &[&7u64.to_le_bytes()],
            vec![
                readonly(world.authority.pubkey()),
                writable(account_of(world, seed)),
            ],
        ),
    );
    lab.run("touch_scalars", read_ix(world, "touch_scalars", seed, &[]));
    lab.run(
        "touch_scalars_mut",
        write_ix(world, "touch_scalars_mut", seed, &[]),
    );

    lab.run("set_u64", write_ix(world, "set_u64", seed, &[&7u64.to_le_bytes()]));
    lab.run("check_u64", read_ix(world, "check_u64", seed, &[&7u64.to_le_bytes()]));
    lab.fails_with(
        "check_u64 with another value",
        read_ix(world, "check_u64", seed, &[&8u64.to_le_bytes()]),
        ERR_WRONG_VALUE,
    );

    let huge = 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10_u128;
    lab.run("set_u128", write_ix(world, "set_u128", seed, &[&huge.to_le_bytes()]));
    lab.run("check_u128", read_ix(world, "check_u128", seed, &[&huge.to_le_bytes()]));
    lab.fails_with(
        "check_u128 with another value",
        read_ix(world, "check_u128", seed, &[&(huge + 1).to_le_bytes()]),
        ERR_WRONG_VALUE,
    );

    lab.run("set_bool", write_ix(world, "set_bool", seed, &[&[1u8]]));
    lab.run("check_bool", read_ix(world, "check_bool", seed, &[&[1u8]]));
    lab.fails_with(
        "check_bool with the other value",
        read_ix(world, "check_bool", seed, &[&[0u8]]),
        ERR_WRONG_VALUE,
    );

    lab.run("set_address", write_ix(world, "set_address", seed, &[key.as_ref()]));
    lab.run("check_address", read_ix(world, "check_address", seed, &[key.as_ref()]));
    lab.fails_with(
        "check_address with another address",
        read_ix(world, "check_address", seed, &[other.as_ref()]),
        ERR_WRONG_VALUE,
    );

    lab.run("set_bytes", write_ix(world, "set_bytes", seed, &[b"abcdefgh"]));
    lab.run("check_bytes", read_ix(world, "check_bytes", seed, &[b"abcdefgh"]));
    lab.fails_with(
        "check_bytes with other bytes",
        read_ix(world, "check_bytes", seed, &[b"abcdefgi"]),
        ERR_WRONG_VALUE,
    );

    if world.support.array {
        let array: Vec<u8> = [1u16, 2, 3, 4].iter().flat_map(|v| v.to_le_bytes()).collect();
        let different: Vec<u8> = [1u16, 2, 3, 5].iter().flat_map(|v| v.to_le_bytes()).collect();
        lab.run("set_array", write_ix(world, "set_array", seed, &[&array]));
        lab.run("check_array", read_ix(world, "check_array", seed, &[&array]));
        lab.fails_with(
            "check_array with another array",
            read_ix(world, "check_array", seed, &[&different]),
            ERR_WRONG_VALUE,
        );
    }
}

fn colors(lab: &mut Lab) {
    let world = lab.world;
    let seed = SEED_COLORS;

    lab.run("init_colors", init_ix(world, "init_colors", seed));
    lab.run("touch_colors", read_ix(world, "touch_colors", seed, &[]));
    lab.run("set_color", write_ix(world, "set_color", seed, &[&[7u8]]));
    lab.run("check_color", read_ix(world, "check_color", seed, &[&[7u8]]));
    lab.fails_with(
        "check_color with another color",
        read_ix(world, "check_color", seed, &[&[0u8]]),
        ERR_WRONG_VALUE,
    );
    lab.rejected(
        "set_color with a byte that names no color",
        write_ix(world, "set_color", seed, &[&[5u8]]),
    );
    lab.ok("set_color to green", write_ix(world, "set_color", seed, &[&[1u8]]));
    lab.ok("check_color green", read_ix(world, "check_color", seed, &[&[1u8]]));
}

fn action_args(kind: u8, fee_bps: u16, amount: u64, to: &Address) -> Vec<u8> {
    let mut bytes = vec![kind];
    bytes.extend_from_slice(&fee_bps.to_le_bytes());
    bytes.extend_from_slice(&amount.to_le_bytes());
    bytes.extend_from_slice(to.as_ref());
    bytes
}

fn actions(lab: &mut Lab) {
    let world = lab.world;
    let seed = SEED_ACTIONS;
    let to = Address::new_from_array([5u8; 32]);
    let nobody = Address::default();

    lab.run("init_actions", init_ix(world, "init_actions", seed));
    lab.run("touch_actions", read_ix(world, "touch_actions", seed, &[]));

    let set_fee = action_args(1, 25, 0, &nobody);
    lab.run("set_action", write_ix(world, "set_action", seed, &[&set_fee]));
    lab.run("check_action", read_ix(world, "check_action", seed, &[&set_fee]));
    lab.fails_with(
        "check_action with another fee",
        read_ix(world, "check_action", seed, &[&action_args(1, 26, 0, &nobody)]),
        ERR_WRONG_VALUE,
    );

    let transfer = action_args(2, 0, 1_000, &to);
    lab.ok("set_action transfer", write_ix(world, "set_action", seed, &[&transfer]));
    lab.ok("check_action transfer", read_ix(world, "check_action", seed, &[&transfer]));
    lab.fails_with(
        "check_action with another amount",
        read_ix(world, "check_action", seed, &[&action_args(2, 0, 1_001, &to)]),
        ERR_WRONG_VALUE,
    );
    lab.rejected(
        "set_action with a kind that names no action",
        write_ix(world, "set_action", seed, &[&action_args(3, 0, 0, &nobody)]),
    );
}

fn maybes(lab: &mut Lab) {
    let world = lab.world;
    let seed = SEED_MAYBES;

    lab.run("init_maybes", init_ix(world, "init_maybes", seed));
    lab.run("touch_maybes", read_ix(world, "touch_maybes", seed, &[]));
    lab.ok("check_none at the start", read_ix(world, "check_none", seed, &[]));
    lab.run("set_some", write_ix(world, "set_some", seed, &[&5u64.to_le_bytes()]));
    lab.run("check_some", read_ix(world, "check_some", seed, &[&5u64.to_le_bytes()]));
    lab.fails_with(
        "check_some with another value",
        read_ix(world, "check_some", seed, &[&6u64.to_le_bytes()]),
        ERR_WRONG_VALUE,
    );
    lab.fails_with(
        "check_none while a value is set",
        read_ix(world, "check_none", seed, &[]),
        ERR_WRONG_VALUE,
    );
    lab.run("clear_maybe", write_ix(world, "clear_maybe", seed, &[]));
    lab.run("check_none", read_ix(world, "check_none", seed, &[]));
    lab.fails_with(
        "check_some after clearing",
        read_ix(world, "check_some", seed, &[&5u64.to_le_bytes()]),
        ERR_WRONG_VALUE,
    );
}

fn scores(lab: &mut Lab) {
    let world = lab.world;
    let seed = SEED_SCORES;
    let check = |len: u8, last: u64| read_ix(world, "check_scores", seed, &[&[len], &last.to_le_bytes()]);

    lab.run("init_scores", init_ix(world, "init_scores", seed));
    lab.run("touch_scores", read_ix(world, "touch_scores", seed, &[]));
    lab.fails_with(
        "pop_score on an empty list",
        write_ix(world, "pop_score", seed, &[]),
        ERR_EMPTY,
    );
    lab.run("push_score", write_ix(world, "push_score", seed, &[&10u64.to_le_bytes()]));
    lab.run("check_scores", check(1, 10));
    for value in [20u64, 30, 40] {
        lab.ok("push_score", write_ix(world, "push_score", seed, &[&value.to_le_bytes()]));
    }
    lab.fails_with(
        "push_score on a full list",
        write_ix(world, "push_score", seed, &[&50u64.to_le_bytes()]),
        ERR_FULL,
    );
    lab.ok("check_scores full", check(4, 40));
    lab.fails_with("check_scores with another length", check(3, 40), ERR_WRONG_VALUE);
    lab.fails_with("check_scores with another last value", check(4, 41), ERR_WRONG_VALUE);
    lab.run("pop_score", write_ix(world, "pop_score", seed, &[]));
    lab.ok("check_scores after a pop", check(3, 30));
    for _ in 0..3 {
        lab.ok("pop_score", write_ix(world, "pop_score", seed, &[]));
    }
    lab.ok("check_scores empty", check(0, 0));
}

fn labels(lab: &mut Lab) {
    let world = lab.world;
    let seed = SEED_LABELS;
    let text = |bytes: &[u8]| {
        let mut padded = [0u8; 8];
        padded[..bytes.len()].copy_from_slice(bytes);
        padded
    };

    lab.run("init_labels", init_ix(world, "init_labels", seed));
    lab.run("touch_labels", read_ix(world, "touch_labels", seed, &[]));
    lab.run("set_label", write_ix(world, "set_label", seed, &[&[4u8], &text(b"abcd")]));
    lab.run("check_label", read_ix(world, "check_label", seed, &[&[4u8], &text(b"abcd")]));
    lab.fails_with(
        "check_label with another text",
        read_ix(world, "check_label", seed, &[&[4u8], &text(b"abce")]),
        ERR_WRONG_VALUE,
    );
    lab.fails_with(
        "check_label with another length",
        read_ix(world, "check_label", seed, &[&[3u8], &text(b"abcd")]),
        ERR_WRONG_VALUE,
    );
    lab.fails_with(
        "set_label with bytes that are not UTF-8",
        write_ix(world, "set_label", seed, &[&[2u8], &text(&[0xff, 0xfe])]),
        ERR_INVALID_TEXT,
    );
    lab.ok("check_label is unchanged", read_ix(world, "check_label", seed, &[&[4u8], &text(b"abcd")]));
    lab.run("clear_label", write_ix(world, "clear_label", seed, &[]));
    lab.ok("check_label empty", read_ix(world, "check_label", seed, &[&[0u8], &text(b"")]));
}

fn signals(lab: &mut Lab) {
    let world = lab.world;
    let key = Address::new_from_array([3u8; 32]);
    let authority = world.authority.pubkey();

    lab.run(
        "noop",
        instruction(world, "noop", &[], vec![signer_r(authority)]),
    );

    let logged = lab.run(
        "emit_log_event",
        instruction(
            world,
            "emit_log_event",
            &[&7u64.to_le_bytes(), key.as_ref()],
            vec![signer_r(authority)],
        ),
    );
    single_event(world, &logged, &event_bytes("Logged", 7, &key));

    let recorded = lab.run(
        "emit_cpi_event",
        instruction(
            world,
            "emit_cpi_event",
            &[&7u64.to_le_bytes(), key.as_ref()],
            vec![
                signer_r(authority),
                readonly(event_authority(&world.program_id)),
                readonly(world.program_id),
            ],
        ),
    );
    cpi_event(world, &recorded, &event_bytes("Recorded", 7, &key));
}

fn slots(lab: &mut Lab) {
    let world = lab.world;
    let seed = SEED_SLOTS;
    let authority = world.authority.pubkey();
    let slot = account_of(world, seed);
    let bump = |present: bool| {
        instruction(
            world,
            "bump_slot",
            &[],
            vec![
                signer_r(authority),
                if present {
                    writable(slot)
                } else {
                    readonly(world.program_id)
                },
            ],
        )
    };
    let check = |value: u64| read_ix(world, "check_slot", seed, &[&value.to_le_bytes()]);

    lab.run("init_slot", init_ix(world, "init_slot", seed));
    lab.run("bump_slot_absent", bump(false));
    lab.run("check_slot", check(0));
    lab.run("bump_slot_present", bump(true));
    lab.ok("check_slot after one bump", check(1));
    lab.fails_with("check_slot with another value", check(0), ERR_WRONG_VALUE);
    lab.ok("bump_slot present again", bump(true));
    lab.ok("check_slot after two bumps", check(2));
}

fn baseline_of(name: &str) -> Option<&'static str> {
    match name {
        "touch_scalars_mut" | "set_u64" | "check_u64" | "set_u128" | "check_u128" | "set_bool" | "check_bool"
        | "set_address" | "check_address" | "set_bytes" | "check_bytes" | "set_array"
        | "check_array" => Some("touch_scalars"),
        "set_color" | "check_color" => Some("touch_colors"),
        "set_action" | "check_action" => Some("touch_actions"),
        "set_some" | "clear_maybe" | "check_some" | "check_none" => Some("touch_maybes"),
        "push_score" | "pop_score" | "check_scores" => Some("touch_scores"),
        "set_label" | "clear_label" | "check_label" => Some("touch_labels"),
        "bump_slot_present" => Some("bump_slot_absent"),
        _ => None,
    }
}

fn above_baseline(units: &BTreeMap<&'static str, u64>) -> BTreeMap<&'static str, i64> {
    units
        .iter()
        .filter_map(|(name, cost)| {
            let baseline = units.get(baseline_of(name)?)?;
            Some((*name, *cost as i64 - *baseline as i64))
        })
        .collect()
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

    let support = implementation.support;
    let mut seeds = vec![SEED_SCALARS, SEED_COLORS, SEED_SCORES, SEED_SLOTS];
    if support.actions {
        seeds.push(SEED_ACTIONS);
    }
    if support.maybes {
        seeds.push(SEED_MAYBES);
    }
    if support.labels {
        seeds.push(SEED_LABELS);
    }
    let world = World {
        key,
        framework: implementation.framework,
        program_id,
        authority: grind_authority(key, &program_id, &seeds),
        stranger: Keypair::new(),
        support,
    };
    for keypair in [&world.authority, &world.stranger] {
        svm.airdrop(&keypair.pubkey(), AIRDROP_LAMPORTS)
            .unwrap_or_else(|_| panic!("{key}: airdrop failed"));
    }

    let mut lab = Lab {
        svm: &mut svm,
        world: &world,
        units: BTreeMap::new(),
    };
    scalars(&mut lab);
    colors(&mut lab);
    if support.actions {
        actions(&mut lab);
    }
    if support.maybes {
        maybes(&mut lab);
    }
    scores(&mut lab);
    if support.labels {
        labels(&mut lab);
    }
    signals(&mut lab);
    slots(&mut lab);
    let units = lab.units;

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
        above_baseline: above_baseline(&units),
        compute_units: units,
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [directory, output] = arguments.as_slice() else {
        panic!("usage: types-lab-harness <bench/types-lab directory> <results.json>");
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
