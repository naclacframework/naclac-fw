//! A cluster that does not pass the runtime's account list (SIMD-0449): a program fails before it
//! reads any account, unless it was built with `account-walk`.

use {
    litesvm::LiteSVM,
    naclac_client::*,
    dup_mut_borsh_client::{
        get_vault_a_pda, get_vault_b_pda,
        instructions::{
            build_init_vault_a, build_init_vault_b, InitVaultAAccounts, InitVaultBAccounts,
        },
        types::PROGRAM_ID,
    },
};

const ACCOUNT_LIST_FEATURE: Address =
    Address::from_str_const("ptr9umikaeAS7ZBBp2fsfRhie16F1V2jCKA2y6gXNAK");

fn turn_the_account_list_off(provider: &NaclacProvider) {
    let ClientBackend::LiteSVM(svm) = &provider.backend else {
        panic!("this test needs the litesvm backend");
    };
    let mut features = LiteSVM::mainnet_feature_set();
    assert!(features.is_active(&ACCOUNT_LIST_FEATURE));
    features.deactivate(&ACCOUNT_LIST_FEATURE);
    let mut svm = svm.lock().unwrap();
    let configured = std::mem::take(&mut *svm).with_feature_set(features);
    *svm = configured;
}

/// Creates one vault with the list and a second one after turning the list off.
fn create_a_vault_without_the_list() -> Result<NaclacTransactionMetadata, NaclacClientError> {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    let provider = NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
    let (vault_a, _) = get_vault_a_pda(&PROGRAM_ID);
    let (vault_b, _) = get_vault_b_pda(&PROGRAM_ID);
    let payer = provider.payer.address();
    let system_program = Address::default();

    build_init_vault_b(
        &provider,
        PROGRAM_ID,
        InitVaultBAccounts { payer, vault_b, system_program },
    )
    .send_and_confirm()
    .expect("init_vault_b should succeed with the account list");

    turn_the_account_list_off(&provider);
    build_init_vault_a(
        &provider,
        PROGRAM_ID,
        InitVaultAAccounts { payer, vault_a, system_program },
    )
    .send_and_confirm()
}

#[cfg(not(feature = "account-walk"))]
#[test]
fn a_program_fails_on_a_cluster_without_the_account_list() {
    match create_a_vault_without_the_list() {
        Err(NaclacClientError::TransactionFailed {
            instruction_err: InstructionError::ProgramFailedToComplete,
            ..
        }) => {}
        other => panic!("expected the program to abort, got {other:?}"),
    }
}

#[cfg(feature = "account-walk")]
#[test]
fn an_account_walk_program_runs_on_a_cluster_without_the_account_list() {
    create_a_vault_without_the_list().expect("the program should walk the accounts itself");
}
