//! Event decoding on hand-built transaction metadata: a log line counts only
//! when the event's own program wrote it, an event is logged as one data
//! field, and an event's payload must be used up exactly, in a log line and in
//! a self-CPI alike.

use {
    base64::Engine,
    bytemuck::{Pod, Zeroable},
    naclac_client::{
        borsh::BorshDeserialize, NaclacEvent, NaclacInnerInstruction, NaclacTransactionMetadata,
        PodError, PodValidate,
    },
    solana_address::Address,
    solana_signature::Signature,
};

const PROGRAM: Address = Address::new_from_array([7; 32]);
const OTHER: Address = Address::new_from_array([8; 32]);
const DISCRIMINATOR: [u8; 2] = [9, 9];
const TAG: [u8; 3] = [1, 2, 3];

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Counter {
    value: u64,
}

impl PodValidate for Counter {
    const TRIVIAL: bool = true;

    fn validate_bytes(_: &[u8]) -> Result<(), PodError> {
        Ok(())
    }
}

impl NaclacEvent for Counter {
    const DISCRIMINATOR: &'static [u8] = &DISCRIMINATOR;
    const PROGRAM_ID: Address = PROGRAM;
    const CPI_TAG: &'static [u8] = &[];
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Tagged {
    value: u64,
}

impl PodValidate for Tagged {
    const TRIVIAL: bool = true;

    fn validate_bytes(_: &[u8]) -> Result<(), PodError> {
        Ok(())
    }
}

impl NaclacEvent for Tagged {
    const DISCRIMINATOR: &'static [u8] = &DISCRIMINATOR;
    const PROGRAM_ID: Address = PROGRAM;
    const CPI_TAG: &'static [u8] = &TAG;
}

#[derive(Debug, PartialEq, BorshDeserialize)]
#[borsh(crate = "naclac_client::borsh")]
struct Tick {
    n: u64,
}

impl NaclacEvent for Tick {
    const DISCRIMINATOR: &'static [u8] = &DISCRIMINATOR;
    const PROGRAM_ID: Address = PROGRAM;
    const CPI_TAG: &'static [u8] = &[];
}

fn frame(value: u64) -> Vec<u8> {
    [DISCRIMINATOR.as_slice(), &value.to_le_bytes()].concat()
}

fn data_line(bytes: &[u8]) -> String {
    format!(
        "Program data: {}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

fn invoke(program: &Address, depth: u8) -> String {
    format!("Program {program} invoke [{depth}]")
}

fn success(program: &Address) -> String {
    format!("Program {program} success")
}

fn meta(
    logs: Vec<String>,
    inner_instructions: Option<Vec<NaclacInnerInstruction>>,
) -> NaclacTransactionMetadata {
    NaclacTransactionMetadata {
        signature: Signature::default(),
        logs,
        compute_units_consumed: 0,
        return_data: Vec::new(),
        inner_instructions,
    }
}

fn counters(logs: Vec<String>) -> Vec<u64> {
    meta(logs, None)
        .parse_events_zero_copy::<Counter>()
        .unwrap()
        .iter()
        .map(|event| event.value)
        .collect()
}

#[test]
fn an_event_the_program_logged_itself_is_decoded() {
    let logs = vec![invoke(&PROGRAM, 1), data_line(&frame(5)), success(&PROGRAM)];
    assert_eq!(counters(logs), vec![5]);
}

#[test]
fn a_line_another_program_logged_is_not_an_event() {
    let logs = vec![
        invoke(&PROGRAM, 1),
        invoke(&OTHER, 2),
        data_line(&frame(5)),
        success(&OTHER),
        success(&PROGRAM),
    ];
    assert!(counters(logs).is_empty());
}

#[test]
fn a_line_logged_after_a_cpi_returns_belongs_to_the_caller_again() {
    let logs = vec![
        invoke(&PROGRAM, 1),
        invoke(&OTHER, 2),
        success(&OTHER),
        data_line(&frame(6)),
        success(&PROGRAM),
    ];
    assert_eq!(counters(logs), vec![6]);
}

#[test]
fn a_failed_cpi_also_hands_the_stack_back() {
    let logs = vec![
        invoke(&PROGRAM, 1),
        invoke(&OTHER, 2),
        format!("Program {OTHER} failed: custom program error: 0x1"),
        data_line(&frame(7)),
        success(&PROGRAM),
    ];
    assert_eq!(counters(logs), vec![7]);
}

#[test]
fn a_program_log_message_cannot_forge_a_bracket() {
    let logs = vec![
        invoke(&PROGRAM, 1),
        invoke(&OTHER, 2),
        "Program log: success".to_string(),
        format!("Program log: Program {OTHER} success"),
        format!("Program log: Program {PROGRAM} invoke [3]"),
        data_line(&frame(8)),
        success(&OTHER),
        success(&PROGRAM),
    ];
    assert!(counters(logs).is_empty());
}

#[test]
fn several_fields_after_the_discriminator_are_an_error() {
    let engine = base64::engine::general_purpose::STANDARD;
    let line = format!(
        "Program data: {} {}",
        engine.encode(DISCRIMINATOR),
        engine.encode(5u64.to_le_bytes())
    );
    let logs = vec![invoke(&PROGRAM, 1), line, success(&PROGRAM)];
    assert!(meta(logs, None)
        .parse_events_zero_copy::<Counter>()
        .is_err());
}

#[test]
fn several_fields_of_another_discriminator_are_skipped() {
    let engine = base64::engine::general_purpose::STANDARD;
    let line = format!(
        "Program data: {} {}",
        engine.encode([1u8, 1]),
        engine.encode(5u64.to_le_bytes())
    );
    let logs = vec![invoke(&PROGRAM, 1), line, success(&PROGRAM)];
    assert!(counters(logs).is_empty());
}

#[test]
fn zero_copy_payload_must_be_exactly_the_event_size() {
    let scoped = |bytes: &[u8]| vec![invoke(&PROGRAM, 1), data_line(bytes), success(&PROGRAM)];

    let mut longer = frame(5);
    longer.push(0);
    let error = meta(scoped(&longer), None)
        .parse_events_zero_copy::<Counter>()
        .unwrap_err();
    assert!(error.to_string().contains("expected exactly 8"), "{error}");

    let mut shorter = frame(5);
    shorter.pop();
    assert!(meta(scoped(&shorter), None)
        .parse_events_zero_copy::<Counter>()
        .is_err());
}

#[test]
fn borsh_payload_must_be_used_up_exactly() {
    let scoped = |bytes: &[u8]| vec![invoke(&PROGRAM, 1), data_line(bytes), success(&PROGRAM)];

    let events = meta(scoped(&frame(5)), None)
        .parse_events_borsh::<Tick>()
        .unwrap();
    assert_eq!(events, vec![Tick { n: 5 }]);

    let mut longer = frame(5);
    longer.push(0);
    let error = meta(scoped(&longer), None)
        .parse_events_borsh::<Tick>()
        .unwrap_err();
    assert!(error.to_string().contains("unexpected byte"), "{error}");
}

#[test]
fn a_self_cpi_payload_must_be_exactly_the_event_size() {
    let event_authority = Address::find_program_address(&[b"__event_authority"], &PROGRAM).0;
    let call = |data: Vec<u8>| NaclacInnerInstruction {
        outer_index: 0,
        stack_height: 2,
        program_id: PROGRAM,
        accounts: vec![event_authority],
        data,
    };
    let payload = [TAG.as_slice(), &frame(5)].concat();

    let events = meta(Vec::new(), Some(vec![call(payload.clone())]))
        .parse_events_zero_copy::<Tagged>()
        .unwrap();
    assert_eq!(events.len(), 1);

    let mut longer = payload;
    longer.push(0);
    assert!(meta(Vec::new(), Some(vec![call(longer)]))
        .parse_events_zero_copy::<Tagged>()
        .is_err());
}
