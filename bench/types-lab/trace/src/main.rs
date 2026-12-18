//! Runs `init_scalars`, then the read-only no-op `touch_scalars`, then the
//! writable no-op `touch_scalars_mut` of a built Types lab program under
//! litesvm's register tracing, writing each transaction's executed instructions
//! to its own directory so the two no-ops can be compared instruction by
//! instruction.
//!
//! Usage: `types-lab-trace <program.so> <program id> <output directory>`

use {
    litesvm::{register_tracing::DefaultRegisterTracingCallback, LiteSVM},
    sha2::{Digest, Sha256},
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::{env, fs},
};

const SEED: &[u8] = b"scalars";
const CANONICAL_BUMP: u8 = 255;
const MAX_GRIND_ATTEMPTS: usize = 4000;
const AIRDROP_LAMPORTS: u64 = 20_000_000_000;

fn discriminator(name: &str) -> Vec<u8> {
    let hash = Sha256::digest(format!("global:{name}").as_bytes());
    hash[..8].to_vec()
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [so_path, program_id, output] = arguments.as_slice() else {
        panic!("usage: types-lab-trace <program.so> <program id> <output directory>");
    };
    let program_id: Address = program_id
        .parse()
        .unwrap_or_else(|_| panic!("{program_id} is not a valid program id"));
    let program_bytes =
        fs::read(so_path).unwrap_or_else(|_| panic!("cannot read the program at {so_path}"));

    let mut svm = LiteSVM::new_debuggable(true);
    svm.add_program(program_id, &program_bytes)
        .unwrap_or_else(|_| panic!("litesvm rejected the program"));

    let authority = (0..MAX_GRIND_ATTEMPTS)
        .map(|_| Keypair::new())
        .find(|keypair| {
            Address::find_program_address(&[SEED, keypair.pubkey().as_ref()], &program_id).1
                == CANONICAL_BUMP
        })
        .unwrap_or_else(|| panic!("no authority with canonical bump {CANONICAL_BUMP} found"));
    svm.airdrop(&authority.pubkey(), AIRDROP_LAMPORTS)
        .unwrap_or_else(|_| panic!("airdrop failed"));
    let account =
        Address::find_program_address(&[SEED, authority.pubkey().as_ref()], &program_id).0;

    let signer = AccountMeta::new_readonly(authority.pubkey(), true);
    let steps = [
        (
            "init_scalars",
            vec![
                AccountMeta::new(authority.pubkey(), true),
                AccountMeta::new(account, false),
                AccountMeta::new_readonly(Address::default(), false),
            ],
        ),
        (
            "touch_scalars",
            vec![signer.clone(), AccountMeta::new_readonly(account, false)],
        ),
        (
            "touch_scalars_mut",
            vec![signer, AccountMeta::new(account, false)],
        ),
    ];

    for (name, accounts) in steps {
        svm.set_invocation_inspect_callback(DefaultRegisterTracingCallback {
            sbf_trace_dir: format!("{output}/{name}"),
            sbf_trace_disassemble: true,
            sbf_trace_filter: String::new(),
        });
        svm.expire_blockhash();
        let instruction = Instruction {
            program_id,
            accounts,
            data: discriminator(name),
        };
        let message = Message::new_with_blockhash(
            &[instruction],
            Some(&authority.pubkey()),
            &svm.latest_blockhash(),
        );
        let transaction =
            VersionedTransaction::try_new(VersionedMessage::Legacy(message), &[&authority])
                .unwrap_or_else(|_| panic!("could not sign the transaction"));
        let meta = svm
            .send_transaction(transaction)
            .unwrap_or_else(|failed| panic!("{name} failed with {:?}", failed.err));
        println!("{name}: {} compute units", meta.compute_units_consumed);
    }
}
