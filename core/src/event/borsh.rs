//! Logs a Borsh-encoded event on the Solana runtime.

use crate::prelude::borsh::{self, BorshSerialize};

/// Logs `discriminator ++ borsh(event)` as one field in a single heap allocation
/// (Borsh has no compile-time size).
pub fn emit<T: BorshSerialize>(event: &T, discriminator: &[u8]) {
    let payload_len = borsh::object_length(event).unwrap_or_else(|_| {
        panic!("event serialization is infallible for all currently-supported field types")
    });
    let mut data =
        crate::prelude::Vec::with_capacity(discriminator.len().saturating_add(payload_len));
    data.extend_from_slice(discriminator);
    borsh::to_writer(&mut data, event).unwrap_or_else(|_| {
        panic!("event serialization is infallible for all currently-supported field types")
    });
    crate::prelude::sol_log_data(&[&data]);
}
