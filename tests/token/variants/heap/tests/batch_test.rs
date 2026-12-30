//! `batch` against the real token programs: the same result as the calls sent one by one, in one
//! CPI, unless the program has the `debug-mode` feature.

use naclac_client::*;
use token_borsh_client::{
    get_mint_authority_pda,
    instructions::{
        build_exercise_batch, build_init_mint_authority, ExerciseBatchAccounts,
        InitMintAuthorityAccounts,
    },
    types::PROGRAM_ID,
};

const PROGRAM: &str = "__NAME__";

/// The program's own `LARGE_BATCH`.
const LARGE_BATCH: u64 = 24;

const ONE_BY_ONE: u8 = 0;
const BATCHED: u8 = 1;
const LARGE: u8 = 2;
const EMPTY: u8 = 3;

type Outcome = Result<NaclacTransactionMetadata, NaclacClientError>;

fn sends_steps_alone() -> bool {
    PROGRAM == "token_wincode"
}

struct Fixture {
    provider: NaclacProvider,
    token_program: Address,
    mint_authority: Address,
    mint: Address,
    source: Address,
    destination: Address,
    spare: Address,
    receiver: Address,
}

impl Fixture {
    fn new(token_program: Address) -> Self {
        let payer = load_node_wallet().expect("Failed to load local Solana keypair");
        let provider =
            NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider");
        let owner = provider.payer.address();
        let (mint_authority, _) = get_mint_authority_pda(&PROGRAM_ID);
        build_init_mint_authority(
            &provider,
            PROGRAM_ID,
            InitMintAuthorityAccounts {
                payer: owner,
                mint_authority,
                system_program: Address::default(),
            },
        )
        .send_and_confirm()
        .expect("init_mint_authority should succeed");

        let mint = Keypair::new();
        naclac_client::utils::create_mint_with_program(
            &provider,
            &mint,
            &mint_authority,
            6,
            &token_program,
        )
        .expect("the mint should be created");
        let token_account = || {
            let account = Keypair::new();
            naclac_client::utils::create_token_account_with_program(
                &provider,
                &account,
                &mint.address(),
                &owner,
                &token_program,
            )
            .expect("the token account should be created");
            account.address()
        };
        let (source, destination, spare) = (token_account(), token_account(), token_account());
        Fixture {
            token_program,
            mint_authority,
            mint: mint.address(),
            source,
            destination,
            spare,
            receiver: Keypair::new().address(),
            provider,
        }
    }

    fn call(&self, mode: u8, amount: u64, spare: Option<Address>) -> Outcome {
        build_exercise_batch(
            &self.provider,
            PROGRAM_ID,
            mode,
            amount,
            ExerciseBatchAccounts {
                owner: self.provider.payer.address(),
                mint_authority: self.mint_authority,
                mint: self.mint,
                source: self.source,
                destination: self.destination,
                spare,
                receiver: self.receiver,
                token_program: self.token_program,
            },
        )
        .send_and_confirm()
    }

    fn balance(&self, address: &Address) -> u64 {
        let data = self.provider.get_account_data(address);
        let data = data.expect("the token account should exist");
        u64::from_le_bytes(data[64..72].try_into().unwrap())
    }

    /// The calls the program itself made to the token program.
    fn token_calls(&self, result: &NaclacTransactionMetadata) -> Vec<Vec<u8>> {
        let calls = result.inner_instructions.as_ref();
        let calls = calls.expect("litesvm reports the inner instructions").iter();
        calls
            .filter(|call| call.stack_height == 2 && call.program_id == self.token_program)
            .map(|call| call.data.clone())
            .collect()
    }
}

#[test]
fn a_batch_does_what_the_separate_calls_do_in_one_cpi() {
    for token_program in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
        let mut costs = Vec::new();
        for mode in [ONE_BY_ONE, BATCHED] {
            let fixture = Fixture::new(token_program);
            let result = fixture
                .call(mode, 400, Some(fixture.spare))
                .expect("the calls should succeed");

            assert_eq!(fixture.balance(&fixture.source), 500);
            assert_eq!(fixture.balance(&fixture.destination), 400);
            let received = fixture.provider.get_account(&fixture.receiver);
            assert!(received.expect("the receiver should be funded").lamports > 0);

            let calls = fixture.token_calls(&result);
            if mode == BATCHED && !sends_steps_alone() {
                assert_eq!(calls.len(), 1, "a batch is one CPI");
                assert_eq!(calls[0][..3], [255, 3, 10]);
            } else {
                let first_bytes: Vec<u8> = calls.iter().map(|data| data[0]).collect();
                assert_eq!(first_bytes, [14, 12, 8, 9]);
            }
            costs.push(result.compute_units_consumed);
        }
        println!("{PROGRAM} {token_program}: {} CU one by one, {} CU batched", costs[0], costs[1]);
        if !sends_steps_alone() {
            assert!(costs[1] < costs[0], "a batch must cost less: {costs:?}");
        }
    }
}

#[test]
fn a_none_step_is_left_out() {
    let fixture = Fixture::new(TOKEN_PROGRAM_ID);
    let result = fixture.call(BATCHED, 400, None).expect("the batch should succeed");
    assert_eq!(fixture.balance(&fixture.source), 500);
    assert_eq!(fixture.balance(&fixture.spare), 0, "the spare account stays open");

    let calls = fixture.token_calls(&result);
    if sends_steps_alone() {
        assert_eq!(calls.len(), 3);
    } else {
        assert_eq!(calls[0].len(), 1 + 12 + 12 + 11);
    }
}

#[test]
fn a_failing_step_undoes_the_steps_before_it() {
    let fixture = Fixture::new(TOKEN_PROGRAM_ID);
    let failed = fixture.call(BATCHED, 1_001, Some(fixture.spare));
    let Err(NaclacClientError::TransactionFailed {
        instruction_err: InstructionError::Custom(1),
        logs,
        ..
    }) = &failed
    else {
        panic!("the transfer should fail with InsufficientFunds: {failed:?}");
    };
    assert_eq!(fixture.balance(&fixture.source), 0);
    assert_eq!(fixture.balance(&fixture.spare), 0);

    let steps: Vec<&str> = logs
        .iter()
        .filter_map(|line| line.strip_prefix("Program log: batch step: "))
        .collect();
    if sends_steps_alone() {
        assert_eq!(steps, ["MintToCheckedStep", "TransferCheckedStep"]);
    } else {
        assert!(steps.is_empty(), "{steps:?}");
    }
}

#[test]
fn a_large_array_of_steps_is_sent() {
    for token_program in [TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID] {
        let fixture = Fixture::new(token_program);
        let result = fixture
            .call(LARGE, 5, None)
            .expect("the large batch should succeed");
        assert_eq!(fixture.balance(&fixture.source), 5 * LARGE_BATCH);
        let expected = if sends_steps_alone() { LARGE_BATCH } else { 1 };
        assert_eq!(fixture.token_calls(&result).len() as u64, expected);
    }
}

#[test]
fn a_batch_without_steps_is_refused() {
    let fixture = Fixture::new(TOKEN_PROGRAM_ID);
    let result = fixture.call(EMPTY, 0, None);
    assert!(
        matches!(
            result,
            Err(NaclacClientError::TransactionFailed {
                instruction_err: InstructionError::InvalidArgument,
                ..
            })
        ),
        "{result:?}"
    );
}
