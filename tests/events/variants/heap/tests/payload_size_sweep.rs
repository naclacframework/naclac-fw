use naclac_client::*;
use events_borsh_client::{
    instructions::{
        build_emit_via_self_cpi_sized, build_emit_via_sol_log_data_sized,
        EmitViaSelfCpiSizedAccounts, EmitViaSolLogDataSizedAccounts,
    },
    types::PROGRAM_ID,
};

fn setup() -> NaclacProvider {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider")
}

/// Real, measured CU cost of both emit mechanisms across a range of payload
/// sizes — answers whether CU scales with payload size, and if so how, for
/// self-CPI vs. `sol_log_data` under solana-program+borsh. Every call reuses
/// the same fresh `provider`/blockhash per size so results aren't polluted
/// by replay-avoidance retries.
#[test]
fn payload_size_cu_sweep() {
    let provider = setup();
    let sizes: [u32; 11] = [0, 8, 32, 128, 256, 512, 768, 1024, 1280, 1536, 2048];

    println!("size_bytes,self_cpi_cu,sol_log_data_cu");
    for size in sizes {
        let self_cpi = build_emit_via_self_cpi_sized(
            &provider,
            PROGRAM_ID,
            size,
            EmitViaSelfCpiSizedAccounts { program: PROGRAM_ID },
        )
        .send_and_confirm()
        .unwrap_or_else(|e| panic!("emit_via_self_cpi_sized(size={size}) should succeed: {e:?}"));

        if let ClientBackend::LiteSVM(svm) = &provider.backend {
            svm.lock().unwrap().expire_blockhash();
        }

        let sol_log = build_emit_via_sol_log_data_sized(
            &provider,
            PROGRAM_ID,
            size,
            EmitViaSolLogDataSizedAccounts { program: PROGRAM_ID },
        )
        .send_and_confirm()
        .unwrap_or_else(|e| {
            panic!("emit_via_sol_log_data_sized(size={size}) should succeed: {e:?}")
        });

        if let ClientBackend::LiteSVM(svm) = &provider.backend {
            svm.lock().unwrap().expire_blockhash();
        }

        println!(
            "{size},{},{}",
            self_cpi.compute_units_consumed, sol_log.compute_units_consumed
        );
    }
}

/// An event is at most 3072 bytes, its 8-byte discriminator and the payload's 4-byte length
/// included. A longer one fails the transaction instead of being lost.
#[test]
fn an_event_above_3072_bytes_fails_the_transaction() {
    const LONGEST_PAYLOAD: u32 = 3072 - 8 - 4;
    let provider = setup();
    let emit = |size: u32| {
        build_emit_via_sol_log_data_sized(
            &provider,
            PROGRAM_ID,
            size,
            EmitViaSolLogDataSizedAccounts { program: PROGRAM_ID },
        )
        .send_and_confirm()
    };

    emit(LONGEST_PAYLOAD).expect("an event of exactly 3072 bytes is logged");

    match emit(LONGEST_PAYLOAD + 1) {
        Err(NaclacClientError::TransactionFailed { logs, .. }) => assert!(
            logs.iter().any(|line| line.contains("event is longer than 3072 bytes")),
            "{logs:?}"
        ),
        other => panic!("an event above 3072 bytes must fail, got {other:?}"),
    }
}
