//! Builds event frames as `tag ++ discriminator ++ wincode(event)`, on the stack when they fit
//! the reserved length and on the heap otherwise.

use crate::{
    cpi::{wincode_len, wincode_stack_len, with_data},
    prelude::wincode::SchemaWrite,
    wincode_config::Config,
};

/// Max combined width of dispatch tag and discriminator (8 bytes each).
const MAX_PREFIX_BYTES: usize = 16;

#[cold]
fn encode_failed() -> ! {
    panic!("event serialization is infallible for all currently-supported field types")
}

/// The stack room a frame of `T` is given.
pub const fn frame_len<T: SchemaWrite<Config, Src = T>>() -> usize {
    wincode_stack_len::<T>(MAX_PREFIX_BYTES)
}

/// Logs `discriminator` followed by Wincode-encoded `event` as a single data field.
#[inline(never)]
pub fn emit<const N: usize, T: SchemaWrite<Config, Src = T>>(event: &T, discriminator: &[u8]) {
    with_frame::<N, T, ()>(&[], discriminator, event, |frame| {
        crate::prelude::sol_log_data(&[frame]);
    });
}

/// Calls `send` with `tag ++ discriminator ++ wincode(event)`. Panics with a static message on
/// failure so `WriteError: Debug` does not pull formatting machinery into the program.
pub fn with_frame<const N: usize, T: SchemaWrite<Config, Src = T>, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R {
    let payload_len = wincode_len(event).unwrap_or_else(|_| encode_failed());
    let len = tag
        .len()
        .saturating_add(discriminator.len())
        .saturating_add(payload_len);
    with_data::<N, R>(
        len,
        |writer| {
            writer.extend_from_slice(tag);
            writer.extend_from_slice(discriminator);
            writer.write_wincode(event, payload_len)
        },
        |frame| Ok(send(frame)),
    )
    .unwrap_or_else(|_| encode_failed())
}

#[cfg(test)]
#[path = "../../tests/unit/event/wincode.rs"]
mod tests;
