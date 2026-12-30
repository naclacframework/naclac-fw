//! Builds event frames as `tag ++ discriminator ++ borsh(event)`, on the stack up to
//! `STACK_DATA_LEN` bytes and on the heap above it.

use crate::{
    cpi::{DataBuf, STACK_DATA_LEN},
    prelude::borsh::BorshSerialize,
};

#[cold]
fn encode_failed() -> ! {
    panic!("event serialization is infallible for all currently-supported field types")
}

/// Calls `send` with `tag ++ discriminator ++ borsh(event)`. The frame is in the caller's own
/// stack frame, which must have room for it.
#[inline(always)]
pub fn with_frame<T: BorshSerialize, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R {
    let mut frame = DataBuf::<STACK_DATA_LEN>::new();
    frame.extend_from_slice(tag);
    frame.extend_from_slice(discriminator);
    if frame.write_borsh(event).is_err() {
        encode_failed()
    }
    send(frame.as_slice())
}

/// Logs `discriminator ++ borsh(event)` as one data field.
#[inline(never)]
pub fn emit<T: BorshSerialize>(event: &T, discriminator: &[u8]) {
    with_frame(&[], discriminator, event, |frame| {
        crate::prelude::sol_log_data(&[frame]);
    });
}
