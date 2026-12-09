//! `translate_transaction_failure` reports an instruction error as
//! `TransactionFailed`, and every other transaction error as
//! `TransactionRejected` carrying the real error, never a placeholder
//! instruction error.

use {
    naclac_client::{translate_transaction_failure, NaclacClientError},
    solana_instruction_error::InstructionError,
    solana_transaction::TransactionError,
};

fn logs() -> Vec<String> {
    vec!["Program log: hello".to_string()]
}

#[test]
fn a_custom_instruction_error_keeps_its_code_and_logs() {
    let error = TransactionError::InstructionError(2, InstructionError::Custom(6000));
    match translate_transaction_failure(&error, logs(), None) {
        NaclacClientError::TransactionFailed {
            instruction_err,
            logs: reported,
            ..
        } => {
            assert_eq!(instruction_err, InstructionError::Custom(6000));
            assert_eq!(reported, logs());
        }
        other => panic!("expected TransactionFailed, got {other:?}"),
    }
}

#[test]
fn a_builtin_instruction_error_is_still_a_failed_instruction() {
    let error = TransactionError::InstructionError(0, InstructionError::InvalidArgument);
    match translate_transaction_failure(&error, logs(), None) {
        NaclacClientError::TransactionFailed {
            instruction_err,
            translated_msg,
            ..
        } => {
            assert_eq!(instruction_err, InstructionError::InvalidArgument);
            assert!(
                translated_msg.contains("InvalidArgument"),
                "{translated_msg}"
            );
        }
        other => panic!("expected TransactionFailed, got {other:?}"),
    }
}

#[test]
fn a_transaction_error_outside_any_instruction_is_rejected_with_the_real_error() {
    let rejected =
        translate_transaction_failure(&TransactionError::BlockhashNotFound, logs(), None);
    match &rejected {
        NaclacClientError::TransactionRejected {
            error,
            logs: reported,
        } => {
            assert_eq!(*error, TransactionError::BlockhashNotFound);
            assert_eq!(*reported, logs());
        }
        other => panic!("expected TransactionRejected, got {other:?}"),
    }
    assert!(rejected.to_string().contains("rejected"), "{rejected}");
}
