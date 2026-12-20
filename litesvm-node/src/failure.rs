//! Reports a failed transaction to JavaScript as a thrown `Error` that keeps
//! the transaction's logs and custom program error code as properties, so
//! callers read them directly instead of parsing the message. The message is
//! the client's own error text, which the TypeScript error translation matches
//! on.

use {
    naclac_client::NaclacClientError,
    napi::bindgen_prelude::{Env, Error, Result, Status},
    solana_instruction_error::InstructionError,
};

/// The logs a failed transaction produced, or `None` for an error that is not
/// a failed transaction.
pub(crate) fn failure_logs(error: &NaclacClientError) -> Option<&[String]> {
    match error {
        NaclacClientError::TransactionFailed { logs, .. }
        | NaclacClientError::TransactionRejected { logs, .. } => Some(logs),
        _ => None,
    }
}

fn custom_program_error_code(error: &NaclacClientError) -> Option<u32> {
    match error {
        NaclacClientError::TransactionFailed {
            instruction_err: InstructionError::Custom(code),
            ..
        } => Some(*code),
        _ => None,
    }
}

fn build_failure(
    env: &Env,
    error: &NaclacClientError,
    listener_error: Option<Error>,
) -> Result<()> {
    let mut js_error = env.create_error(Error::from_reason(error.to_string()))?;
    if let Some(logs) = failure_logs(error) {
        js_error.set("logs", logs.to_vec())?;
    }
    if let Some(code) = custom_program_error_code(error) {
        js_error.set("customProgramErrorCode", code)?;
    }
    if let Some(listener_error) = listener_error {
        js_error.set("listenerError", listener_error)?;
    }
    env.throw(js_error)
}

/// Throws `error` as a JavaScript `Error` carrying `logs`,
/// `customProgramErrorCode` and, when a logs listener threw while the failed
/// transaction was being announced, that exception as `listenerError`. The
/// returned value marks the exception as already thrown; the caller returns it
/// from the napi method.
pub(crate) fn throw_failure(
    env: &Env,
    error: &NaclacClientError,
    listener_error: Option<Error>,
) -> Error {
    match build_failure(env, error, listener_error) {
        Ok(()) => Error::new(Status::PendingException, String::new()),
        Err(build_error) => build_error,
    }
}
