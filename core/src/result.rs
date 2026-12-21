//! The result type of each runtime, and the conversion of an instruction result into the value
//! the pinocchio entrypoint returns.

#[cfg(feature = "pinocchio")]
use pinocchio::{error::ProgramError, ProgramResult};

#[cfg(not(feature = "pinocchio"))]
pub type NaclacResult<T = (), E = solana_program_error::ProgramError> = core::result::Result<T, E>;

#[cfg(feature = "pinocchio")]
pub type NaclacResult<T = (), E = pinocchio::error::ProgramError> = core::result::Result<T, E>;

/// Inlined per dispatch arm so `Ok` returns `SUCCESS` directly.
#[cfg(feature = "pinocchio")]
#[doc(hidden)]
#[inline(always)]
pub fn program_result_to_u64(result: ProgramResult) -> u64 {
    match result {
        Ok(()) => pinocchio::SUCCESS,
        Err(error) => program_error_to_u64(error),
    }
}

#[cfg(feature = "pinocchio")]
#[cold]
#[inline(never)]
fn program_error_to_u64(error: ProgramError) -> u64 {
    error.into()
}
