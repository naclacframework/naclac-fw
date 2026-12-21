//! Sysvar helpers.

use crate::prelude::{Clock, Result, Sysvar};

/// The Unix timestamp of the `Clock` sysvar.
#[inline(always)]
#[cfg(not(feature = "pinocchio"))]
pub fn unix_timestamp() -> Result<i64> {
    <Clock as Sysvar>::get().map(|c| c.unix_timestamp)
}

#[inline(always)]
#[cfg(feature = "pinocchio")]
pub fn unix_timestamp() -> Result<i64> {
    Ok(Clock::get()?.unix_timestamp)
}
