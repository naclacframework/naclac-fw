use naclac_client::*;
use realloc_client::{
    get_growable_pda,
    instructions::{
        build_init_growable, build_resize_growable, build_resize_seen, InitGrowableAccounts,
        ResizeGrowableAccounts, ResizeSeenAccounts,
    },
    types::PROGRAM_ID,
};

fn setup() -> NaclacProvider {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider")
}

/// Growing: the account's real on-chain byte length actually changes, the
/// payer actually funds the rent top-up, and — critically — the newly
/// allocated bytes are genuinely zeroed. `realloc` has no option to skip that,
/// so this observes the real account memory after a grow.
#[test]
fn growing_resizes_funds_and_zeroes_new_bytes() {
    let provider = setup();
    let (growable_pda, _bump) = get_growable_pda(&PROGRAM_ID);

    build_init_growable(
        &provider,
        PROGRAM_ID,
        InitGrowableAccounts {
            payer: provider.payer.address(),
            growable: growable_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_growable should succeed");

    let initial_account = provider.get_account(&growable_pda).expect("growable should exist");
    let initial_len = initial_account.data.len();
    let initial_lamports = initial_account.lamports;

    let payer_lamports_before = provider
        .get_account(&provider.payer.address())
        .expect("payer should exist")
        .lamports;

    let new_space: u64 = 500;
    build_resize_growable(
        &provider,
        PROGRAM_ID,
        new_space,
        ResizeGrowableAccounts {
            payer: provider.payer.address(),
            growable: growable_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("resize_growable (grow) should succeed");

    let grown_account = provider.get_account(&growable_pda).expect("growable should exist");
    assert_eq!(
        grown_account.data.len(),
        new_space as usize,
        "the account's real on-chain byte length must match the requested new space"
    );
    assert!(
        grown_account.lamports > initial_lamports,
        "growing must top up lamports to stay rent-exempt at the new size"
    );

    let payer_lamports_after = provider
        .get_account(&provider.payer.address())
        .expect("payer should exist")
        .lamports;
    assert!(
        payer_lamports_after < payer_lamports_before,
        "the rent top-up must actually come from the payer"
    );

    assert!(
        grown_account.data[initial_len..].iter().all(|&b| b == 0),
        "newly-grown bytes must be zeroed, not left as stale/uninitialized memory"
    );
}

/// Shrinking: the account's real byte length actually decreases, and the
/// now-excess rent is refunded back to the payer — the real bug found
/// while reading `realloc.rs` (no refund logic existed at all before this
/// fix) and fixed as part of this test case, not left as an unverified
/// code-reading claim.
#[test]
fn shrinking_resizes_and_refunds_excess_rent() {
    let provider = setup();
    let (growable_pda, _bump) = get_growable_pda(&PROGRAM_ID);

    build_init_growable(
        &provider,
        PROGRAM_ID,
        InitGrowableAccounts {
            payer: provider.payer.address(),
            growable: growable_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_growable should succeed");

    build_resize_growable(
        &provider,
        PROGRAM_ID,
        1000,
        ResizeGrowableAccounts {
            payer: provider.payer.address(),
            growable: growable_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("resize_growable (grow to 1000) should succeed");

    let grown_lamports = provider
        .get_account(&growable_pda)
        .expect("growable should exist")
        .lamports;
    let payer_lamports_before_shrink = provider
        .get_account(&provider.payer.address())
        .expect("payer should exist")
        .lamports;

    let smaller_space: u64 = 50;
    build_resize_growable(
        &provider,
        PROGRAM_ID,
        smaller_space,
        ResizeGrowableAccounts {
            payer: provider.payer.address(),
            growable: growable_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("resize_growable (shrink) should succeed");

    let shrunk_account = provider.get_account(&growable_pda).expect("growable should exist");
    assert_eq!(shrunk_account.data.len(), smaller_space as usize);
    assert!(
        shrunk_account.lamports < grown_lamports,
        "shrinking must reduce the account's lamports back toward the new, smaller \
         rent-exempt minimum instead of leaving it over-funded forever"
    );

    let payer_lamports_after_shrink = provider
        .get_account(&provider.payer.address())
        .expect("payer should exist")
        .lamports;
    assert!(
        payer_lamports_after_shrink > payer_lamports_before_shrink,
        "the excess rent freed by shrinking must actually be refunded to the payer"
    );
}

const ACCOUNT_DATA_TOO_SMALL_AT_FIELD_1: u32 = 10_000 + 100 + 10;

fn assert_custom_code(result: Result<NaclacTransactionMetadata, NaclacClientError>, expected: u32) {
    match result {
        Err(NaclacClientError::TransactionFailed {
            instruction_err: InstructionError::Custom(code),
            ..
        }) => assert_eq!(code, expected, "wrong custom error code"),
        other => panic!("expected a Custom({expected}) transaction failure, got {other:?}"),
    }
}

#[test]
fn shrinking_below_the_account_type_size_is_rejected() {
    let provider = setup();
    let (growable_pda, _bump) = get_growable_pda(&PROGRAM_ID);

    build_init_growable(
        &provider,
        PROGRAM_ID,
        InitGrowableAccounts {
            payer: provider.payer.address(),
            growable: growable_pda,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_growable should succeed");

    let initial_len = provider
        .get_account(&growable_pda)
        .expect("growable should exist")
        .data
        .len();

    for below_the_type in [1u64, 8] {
        let result = build_resize_growable(
            &provider,
            PROGRAM_ID,
            below_the_type,
            ResizeGrowableAccounts {
                payer: provider.payer.address(),
                growable: growable_pda,
                system_program: Address::default(),
            },
        )
        .send_and_confirm();
        assert_custom_code(result, ACCOUNT_DATA_TOO_SMALL_AT_FIELD_1);

        let account = provider
            .get_account(&growable_pda)
            .expect("growable should still exist");
        assert_eq!(account.data.len(), initial_len);
    }
}

fn init(provider: &NaclacProvider) -> Address {
    let (growable, _bump) = get_growable_pda(&PROGRAM_ID);
    build_init_growable(
        provider,
        PROGRAM_ID,
        InitGrowableAccounts {
            payer: provider.payer.address(),
            growable,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("init_growable should succeed");
    growable
}

fn resize(provider: &NaclacProvider, growable: Address, new_space: u64) {
    build_resize_growable(
        provider,
        PROGRAM_ID,
        new_space,
        ResizeGrowableAccounts {
            payer: provider.payer.address(),
            growable,
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("resize_growable should succeed");
}

fn resize_seen(provider: &NaclacProvider, growable: Address, new_space: u64, expected_len: u64) {
    build_resize_seen(
        provider,
        PROGRAM_ID,
        new_space,
        expected_len,
        ResizeSeenAccounts {
            payer: provider.payer.address(),
            growable,
            receiver: Address::new_from_array([7; 32]),
            system_program: Address::default(),
        },
    )
    .send_and_confirm()
    .expect("the handler should see the expected length and be able to make a CPI");
    let account = provider.get_account(&growable).expect("growable should exist");
    assert_eq!(account.data.len(), new_space as usize);
}

/// Growing happens before the handler. Shrinking happens after it, so a CPI in the handler is not
/// refused for the rent refund.
#[test]
fn the_handler_sees_a_grown_account_and_an_account_not_yet_shrunk() {
    let provider = setup();
    let growable = init(&provider);
    resize_seen(&provider, growable, 500, 500);
    resize_seen(&provider, growable, 100, 500);
}

/// Lamports the account holds beyond its rent are its own: growing takes none of them, and
/// shrinking refunds the rent of the removed bytes only.
#[test]
fn a_resize_never_pays_out_lamports_that_are_not_rent() {
    const DEPOSIT: u64 = 5_000_000_000;
    let provider = setup();
    let growable = init(&provider);
    let lamports = || provider.get_account(&growable).unwrap().lamports;
    let minimum = |space| {
        provider
            .get_minimum_balance_for_rent_exemption(space)
            .unwrap()
    };

    let funded = lamports() + DEPOSIT;
    provider.set_account_lamports(&growable, funded).unwrap();
    resize(&provider, growable, 500);
    assert_eq!(lamports(), funded);

    resize(&provider, growable, 100);
    assert_eq!(lamports(), funded - (minimum(500) - minimum(100)));
}
