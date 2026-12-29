//! Builds event frames as `tag ++ discriminator ++ borsh(event)`, on the stack up to
//! `STACK_DATA_LEN` bytes and on the heap above it.

use crate::{
    cpi::{borsh_len, with_data, STACK_DATA_LEN},
    prelude::borsh::BorshSerialize,
};

#[cold]
fn encode_failed() -> ! {
    panic!("event serialization is infallible for all currently-supported field types")
}

/// Calls `send` with `tag ++ discriminator ++ borsh(event)`.
pub fn with_frame<T: BorshSerialize, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R {
    let payload_len = borsh_len(event).unwrap_or_else(|_| encode_failed());
    let len = tag
        .len()
        .saturating_add(discriminator.len())
        .saturating_add(payload_len);
    with_data::<STACK_DATA_LEN, R>(
        len,
        |writer| {
            writer.extend_from_slice(tag);
            writer.extend_from_slice(discriminator);
            writer.write_borsh(event, payload_len)
        },
        |frame| Ok(send(frame)),
    )
    .unwrap_or_else(|_| encode_failed())
}

/// Logs `discriminator ++ borsh(event)` as one data field.
#[inline(never)]
pub fn emit<T: BorshSerialize>(event: &T, discriminator: &[u8]) {
    with_frame(&[], discriminator, event, |frame| {
        crate::prelude::sol_log_data(&[frame]);
    });
}
