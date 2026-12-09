//! `#[event_cpi]` with non-default discriminator widths. The reserved tag takes
//! the program's *instruction* width (1 here) and the event keeps its own
//! (4 here); the two are separate fields of the self-CPI payload, so they
//! must never be confused. Also proves a handler without `#[event_cpi]` still
//! works beside the ones that have it, and that two handlers sharing one
//! `#[event_cpi]` accounts struct both emit.

use event_cpi_widths_borsh_client::{
    instructions::{
        build_emit_a, build_emit_b, build_emit_bulky, build_quiet, EmitAAccounts, EmitBAccounts,
        EmitBulkyAccounts, QuietAccounts,
    },
    types::{Bulky, Ticked, PROGRAM_ID},
};
use naclac_client::*;

/// `naclac_syn::discriminator::event_dispatch_tag(1)`.
const TAG: [u8; 1] = [34];
const EVENT_DISCRIMINATOR: [u8; 4] = [9, 8, 7, 6];
const BULKY_DISCRIMINATOR: [u8; 4] = [5, 4, 3, 2];
const BULKY_PAYLOAD_LEN: usize = 19 * 32;

fn setup() -> NaclacProvider {
    let payer = load_node_wallet().expect("Failed to load local Solana keypair");
    NaclacProvider::new("litesvm", payer).expect("Failed to construct NaclacProvider")
}

fn events_of(meta: &NaclacTransactionMetadata) -> Vec<Ticked> {
    #[cfg(feature = "bytemuck")]
    let events = meta.parse_events_zero_copy();
    #[cfg(feature = "borsh")]
    let events = meta.parse_events_borsh();
    #[cfg(feature = "wincode")]
    let events = meta.parse_events_wincode();
    events.expect("the transaction's events must parse")
}

fn bulky_events_of(meta: &NaclacTransactionMetadata) -> Vec<Bulky> {
    #[cfg(feature = "bytemuck")]
    let events = meta.parse_events_zero_copy();
    #[cfg(feature = "borsh")]
    let events = meta.parse_events_borsh();
    #[cfg(feature = "wincode")]
    let events = meta.parse_events_wincode();
    events.expect("the transaction's events must parse")
}

fn event_authority() -> Address {
    Address::find_program_address(&[b"__event_authority"], &PROGRAM_ID).0
}

fn error_text<T: std::fmt::Debug, E: std::fmt::Debug>(result: Result<T, E>) -> String {
    format!("{:?}", result.expect_err("expected the transaction to fail"))
}

#[test]
fn the_tag_and_the_event_discriminator_each_use_their_own_width() {
    let provider = setup();
    let meta = build_emit_a(
        &provider,
        PROGRAM_ID,
        EmitAAccounts {
            event_authority: event_authority(),
            program: PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("emit_a should succeed");

    let inner = meta
        .inner_instructions
        .as_ref()
        .expect("litesvm must supply inner instructions");
    assert_eq!(inner.len(), 1);
    let data = &inner[0].data;
    assert_eq!(data.len(), TAG.len() + EVENT_DISCRIMINATOR.len() + 8);
    assert_eq!(&data[..1], &TAG[..]);
    assert_eq!(&data[1..5], &EVENT_DISCRIMINATOR[..]);
    assert_eq!(&data[5..], &11u64.to_le_bytes()[..]);

    let events = events_of(&meta);
    assert_eq!(events.len(), 1);
    let ticked = events[0].n;
    assert_eq!(ticked, 11);
}

#[test]
fn two_handlers_sharing_one_accounts_struct_both_emit() {
    let provider = setup();
    let first = build_emit_a(
        &provider,
        PROGRAM_ID,
        EmitAAccounts {
            event_authority: event_authority(),
            program: PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("emit_a should succeed");
    let second = build_emit_b(
        &provider,
        PROGRAM_ID,
        EmitBAccounts {
            event_authority: event_authority(),
            program: PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("emit_b should succeed");

    let first_events = events_of(&first);
    let second_events = events_of(&second);
    assert_eq!(first_events.iter().map(|e| e.n).collect::<Vec<_>>(), vec![11]);
    assert_eq!(second_events.iter().map(|e| e.n).collect::<Vec<_>>(), vec![22]);
}

#[test]
fn an_event_over_512_bytes_is_sent_and_decoded_on_every_layout() {
    let provider = setup();
    let meta = build_emit_bulky(
        &provider,
        PROGRAM_ID,
        EmitBulkyAccounts {
            event_authority: event_authority(),
            program: PROGRAM_ID,
        },
    )
    .send_and_confirm()
    .expect("emit_bulky should succeed");

    let inner = meta
        .inner_instructions
        .as_ref()
        .expect("litesvm must supply inner instructions");
    assert_eq!(inner.len(), 1);
    let data = &inner[0].data;
    assert_eq!(
        data.len(),
        TAG.len() + BULKY_DISCRIMINATOR.len() + BULKY_PAYLOAD_LEN
    );
    assert!(data.len() > 512);
    assert_eq!(&data[..1], &TAG[..]);
    assert_eq!(&data[1..5], &BULKY_DISCRIMINATOR[..]);

    let events = bulky_events_of(&meta);
    assert_eq!(events.len(), 1);
    let payload = events[0].payload;
    assert_eq!(payload, [[7u8; 32]; 19]);
}

#[test]
fn a_handler_without_event_cpi_works_beside_the_ones_that_have_it() {
    let provider = setup();
    let meta = build_quiet(
        &provider,
        PROGRAM_ID,
        QuietAccounts {
            caller: provider.payer.address(),
        },
    )
    .send_and_confirm()
    .expect("quiet should succeed");
    assert_eq!(meta.inner_instructions.as_ref().map(Vec::len), Some(0));
    let events = events_of(&meta);
    assert!(events.is_empty());
}

#[test]
fn the_reserved_tag_is_matched_at_the_instruction_width() {
    let provider = setup();

    // The tag alone reaches the receive arm, which then finds no authority.
    let recognized =
        error_text(InstructionBuilder::new(&provider, PROGRAM_ID, TAG.to_vec()).send_and_confirm());
    assert!(recognized.contains("Custom(10016)"), "{recognized}");

    // One byte off is not the tag, and is not a real instruction either.
    let mut off_by_one = TAG.to_vec();
    off_by_one[0] ^= 0xFF;
    let unknown =
        error_text(InstructionBuilder::new(&provider, PROGRAM_ID, off_by_one).send_and_confirm());
    assert!(unknown.contains("Custom(10012)"), "{unknown}");
}
