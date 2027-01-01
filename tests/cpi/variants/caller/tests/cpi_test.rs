use naclac_client::*;
use cpi_caller_client::{
    get_caller_authority_pda,
    instructions::{
        build_call_authorized_increment, build_call_record_list, build_call_record_long_tail,
        build_call_record_tail, build_call_setup_counter, build_call_system_transfer, build_init_caller_authority,
        CallAuthorizedIncrementAccounts, CallRecordListAccounts, CallRecordLongTailAccounts,
        CallRecordTailAccounts,
        CallSetupCounterAccounts, CallSystemTransferAccounts, InitCallerAuthorityAccounts,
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

const RUNTIME: &str = "__RUNTIME__";
/// The one pinocchio caller built with `cpi-heap`.
const CPI_HEAP_PROGRAM: &str = "cpi_caller_wincode_pinocchio";
const PROGRAM: &str = "__NAME__";

/// The digest `cpi_callee`'s `record_list` stores, computed independently.
fn list_digest(listed: &[Address]) -> u64 {
    listed.iter().fold(listed.len() as u64, |digest, address| {
        digest
            .wrapping_mul(31)
            .wrapping_add(u64::from(address.as_ref()[0]))
    })
}

/// A list forwarded over CPI arrives whole and in order. The callee declares one
/// account, so a list of 63 makes 64 accounts, the most one pinocchio CPI
/// takes; a longer list is refused there, never cut short.
#[test]
fn a_remaining_list_arrives_whole_over_cpi_or_is_refused() {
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

    let distinct = [Address::default(), provider.payer.address(), CALLER_PROGRAM_ID];
    for count in [0, 3, 32, 33, 63, 64, 70] {
        let listed: Vec<Address> = (0..count).map(|index| distinct[index % 3]).collect();
        let metas = listed
            .iter()
            .map(|&address| AccountMeta {
                address,
                is_signer: false,
                is_writable: false,
            })
            .collect();
        let result = build_call_record_list(
            &provider,
            CALLER_PROGRAM_ID,
            CallRecordListAccounts {
                counter: counter_pda,
                callee_program: CALLEE_PROGRAM_ID,
                listed: metas,
            },
        )
        .send_and_confirm();

        if RUNTIME == "pinocchio" && PROGRAM != CPI_HEAP_PROGRAM && count > 63 {
            match result {
                Err(NaclacClientError::TransactionFailed {
                    instruction_err: InstructionError::Custom(code),
                    ..
                }) => assert_eq!(code, 10030, "{count} listed accounts"),
                other => panic!("{count} listed accounts must be refused, got {other:?}"),
            }
        } else {
            result.expect("the list fits one CPI");
            let counter =
                fetch_counter(&provider, &counter_pda).expect("counter should be readable");
            let stored = counter.value;
            assert_eq!(stored, list_digest(&listed), "{count} listed accounts");
        }
    }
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

/// The data of one CPI is at most 3072 bytes, the callee's 8-byte discriminator and the tag
/// included. A longer call fails before it is sent, with `CpiDataTooLarge`.
#[test]
fn a_cpi_with_more_than_3072_bytes_of_data_is_refused() {
    const LONGEST_TAIL: u16 = 3072 - 8 - 8;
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

    let send = |tag: u64, len: u16| {
        build_call_record_long_tail(
            &provider,
            CALLER_PROGRAM_ID,
            tag,
            len,
            CallRecordLongTailAccounts {
                counter: counter_pda,
                callee_program: CALLEE_PROGRAM_ID,
            },
        )
        .send_and_confirm()
    };

    send(1, LONGEST_TAIL).expect("3072 bytes of data fit one CPI");
    let counter = fetch_counter(&provider, &counter_pda).expect("counter should be readable");
    let stored = counter.value;
    assert_eq!(stored, tail_digest(1, &[7; LONGEST_TAIL as usize]));

    for len in [LONGEST_TAIL + 1, 4096] {
        match send(2, len) {
            Err(NaclacClientError::TransactionFailed {
                instruction_err: InstructionError::Custom(code),
                ..
            }) => assert_eq!(code, 10043, "a tail of {len} bytes"),
            other => panic!("a tail of {len} bytes must be refused, got {other:?}"),
        }
    }
}
