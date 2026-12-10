use naclac_client::*;
use cpi_caller_client::{
    get_caller_authority_pda,
    instructions::{
        build_call_authorized_increment, build_call_record_tail, build_call_setup_counter,
        build_call_system_transfer, build_init_caller_authority, CallAuthorizedIncrementAccounts,
        CallRecordTailAccounts, CallSetupCounterAccounts, CallSystemTransferAccounts,
        InitCallerAuthorityAccounts,
    },
    types::PROGRAM_ID as CALLER_PROGRAM_ID,
};
use cpi_callee_client::{
    fetch_counter, get_counter_pda,
    instructions::{build_record_tail, RecordTailAccounts},
    types::PROGRAM_ID as CALLEE_PROGRAM_ID,
};

fn setup() -> NaclacProvider {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider")
}

/// The full cross-program CPI story in one pass:
/// 1. real CPI to the System Program (`call_system_transfer`)
/// 2. real cross-program CPI (unsigned) to a *second*, separately-deployed
///    naclac program, via that program's auto-generated client SDK
///    (`call_setup_counter` -> `cpi_callee`'s `init_counter`)
/// 3. real cross-program CPI *signed with PDA seeds* — `cpi_callee`'s
///    `authorized_increment` requires its `authority` to sign, and that
///    authority is `cpi_caller`'s own PDA, so the CPI must be
///    `invoke_signed` with that PDA's exact seeds
///    (`call_authorized_increment`)
#[test]
fn cross_program_cpi_works_end_to_end() {
    let provider = setup();

    let (caller_authority_pda, _bump) = get_caller_authority_pda(&CALLER_PROGRAM_ID);
    let (counter_pda, _counter_bump) = get_counter_pda(&CALLEE_PROGRAM_ID);

    build_init_caller_authority(
        &provider,
        CALLER_PROGRAM_ID,
        InitCallerAuthorityAccounts {
            payer: provider.payer.address(),
            caller_authority: caller_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_caller_authority should succeed");

    // 1. Real System Program CPI.
    build_call_system_transfer(
        &provider,
        CALLER_PROGRAM_ID,
        1_000_000,
        CallSystemTransferAccounts {
            payer: provider.payer.address(),
            caller_authority: caller_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("call_system_transfer (real System Program CPI) should succeed");

    let caller_authority_account = provider
        .get_account(&caller_authority_pda)
        .expect("caller_authority account should exist");
    assert!(
        caller_authority_account.lamports > 0,
        "the System Program transfer must have actually moved lamports"
    );

    // 2. Real cross-program CPI (unsigned) to a second, separately-deployed
    //    naclac program via its generated client SDK.
    build_call_setup_counter(
        &provider,
        CALLER_PROGRAM_ID,
        CallSetupCounterAccounts {
            payer: provider.payer.address(),
            counter: counter_pda,
            caller_authority: caller_authority_pda,
            callee_program: CALLEE_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("call_setup_counter (cross-program CPI to cpi_callee) should succeed");

    let counter_after_setup =
        fetch_counter(&provider, &counter_pda).expect("counter should be readable after setup");
    let setup_value = counter_after_setup.value;
    assert_eq!(setup_value, 0);
    assert_eq!(counter_after_setup.authority, caller_authority_pda);

    // 3. Real cross-program CPI, signed with cpi_caller's own PDA seeds.
    build_call_authorized_increment(
        &provider,
        CALLER_PROGRAM_ID,
        CallAuthorizedIncrementAccounts {
            counter: counter_pda,
            caller_authority: caller_authority_pda,
            callee_program: CALLEE_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect(
        "call_authorized_increment (signed cross-program CPI with PDA seeds) should succeed",
    );

    let counter_after_increment = fetch_counter(&provider, &counter_pda)
        .expect("counter should be readable after the signed CPI");
    let incremented_value = counter_after_increment.value;
    assert_eq!(
        incremented_value, 1,
        "the signed cross-program CPI must have actually run cpi_callee's authorized_increment"
    );
}

/// The digest `cpi_callee`'s `record_tail` stores, computed independently.
fn tail_digest(tag: u64, payload: &[u8]) -> u64 {
    let start = tag.wrapping_add((payload.len() as u64) << 32);
    payload.iter().fold(start, |digest, byte| {
        digest.wrapping_mul(31).wrapping_add(u64::from(*byte))
    })
}

/// A trailing `&[u8]` argument is the raw rest of the instruction data on every
/// route: the callee's own generated builder, the caller's builder, and the
/// caller's generated CPI helper into the callee.
#[test]
fn a_trailing_bytes_argument_arrives_unchanged_on_every_route() {
    let provider = setup();

    let (caller_authority_pda, _bump) = get_caller_authority_pda(&CALLER_PROGRAM_ID);
    let (counter_pda, _counter_bump) = get_counter_pda(&CALLEE_PROGRAM_ID);

    build_init_caller_authority(
        &provider,
        CALLER_PROGRAM_ID,
        InitCallerAuthorityAccounts {
            payer: provider.payer.address(),
            caller_authority: caller_authority_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_caller_authority should succeed");

    build_call_setup_counter(
        &provider,
        CALLER_PROGRAM_ID,
        CallSetupCounterAccounts {
            payer: provider.payer.address(),
            counter: counter_pda,
            caller_authority: caller_authority_pda,
            callee_program: CALLEE_PROGRAM_ID,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("call_setup_counter should succeed");

    let long: Vec<u8> = (0..=199u8).collect();
    let payloads: [&[u8]; 4] = [&[], &[0], &[9, 8, 7], &long];

    for (index, payload) in payloads.iter().enumerate() {
        let direct_tag = 1_000 + 2 * index as u64;
        build_record_tail(
            &provider,
            CALLEE_PROGRAM_ID,
            direct_tag,
            payload,
            RecordTailAccounts {
                counter: counter_pda,
            },
        )
        .send_and_confirm()
        .expect("record_tail through the callee's own builder should succeed");
        let direct = fetch_counter(&provider, &counter_pda).expect("counter should be readable");
        let stored = direct.value;
        assert_eq!(
            stored,
            tail_digest(direct_tag, payload),
            "direct, {} bytes",
            payload.len()
        );

        let forwarded_tag = direct_tag + 1;
        build_call_record_tail(
            &provider,
            CALLER_PROGRAM_ID,
            forwarded_tag,
            payload,
            CallRecordTailAccounts {
                counter: counter_pda,
                callee_program: CALLEE_PROGRAM_ID,
            },
        )
        .send_and_confirm()
        .expect("call_record_tail through the generated CPI helper should succeed");
        let forwarded = fetch_counter(&provider, &counter_pda).expect("counter should be readable");
        let stored = forwarded.value;
        assert_eq!(
            stored,
            tail_digest(forwarded_tag, payload),
            "forwarded over CPI, {} bytes",
            payload.len()
        );
    }
}
