//! `batch` costs no more than the batch of the official `pinocchio-token` crate.

use naclac_client::*;
use token_client::{
    instructions::{build_compare_batch, CompareBatchAccounts},
    types::PROGRAM_ID,
};

/// Sends the four calls and returns the compute units used and the balances of the source and the
/// destination.
fn run(use_official: u8) -> (u64, u64, u64) {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider =
        NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
    let owner = provider.payer.address();
    let mint = Keypair::new();
    create_mint(&provider, &mint, &owner, 6).expect("the mint should be created");
    let token_account = || {
        let account = Keypair::new();
        create_token_account(&provider, &account, &mint.address(), &owner)
            .expect("the token account should be created");
        account.address()
    };
    let (source, destination, spare) = (token_account(), token_account(), token_account());

    let result = build_compare_batch(
        &provider,
        PROGRAM_ID,
        use_official,
        400,
        CompareBatchAccounts {
            owner,
            mint: mint.address(),
            source,
            destination,
            spare,
            receiver: Keypair::new().address(),
            token_program: TOKEN_PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("the batch should succeed");
    let calls = result.inner_instructions.expect("litesvm reports the inner instructions");
    assert_eq!(calls.len(), 1);

    let balance = |address: &Address| {
        let data = provider.get_account_data(address).expect("the token account should exist");
        u64::from_le_bytes(data[64..72].try_into().unwrap())
    };
    let units = result.compute_units_consumed;
    (units, balance(&source), balance(&destination))
}

#[test]
fn a_batch_costs_no_more_than_the_official_crates() {
    let (ours, ours_source, ours_destination) = run(0);
    let (official, official_source, official_destination) = run(1);
    println!("batch of four steps: {ours} CU, official pinocchio-token: {official} CU");
    assert_eq!((ours_source, ours_destination), (500, 400));
    assert_eq!((official_source, official_destination), (500, 400));
    assert!(ours <= official, "ours costs {ours} CU, the official one {official}");
}
