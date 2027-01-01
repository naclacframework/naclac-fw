//! Builds event frames as `tag ++ discriminator ++ wincode(event)` in a stack buffer.

use crate::{
    cpi::{wincode_stack_len, with_wincode_data},
    prelude::wincode::SchemaWrite,
    wincode_config::Config,
};

/// Max combined width of dispatch tag and discriminator (8 bytes each).
const MAX_PREFIX_BYTES: usize = 16;

#[cold]
fn encode_failed() -> ! {
    panic!("event is longer than 3072 bytes, or failed to serialize")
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

/// Calls `send` with `tag ++ discriminator ++ wincode(event)`. Panics if they do not fit `N`
/// bytes, with a static message so that `WriteError: Debug` does not pull formatting machinery
/// into the program.
#[inline(always)]
pub fn with_frame<const N: usize, T: SchemaWrite<Config, Src = T>, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R {
    with_wincode_data::<N, T, R>(tag, discriminator, event, |frame| Ok(send(frame)))
        .unwrap_or_else(|_| encode_failed())
}

#[cfg(test)]
#[path = "../../tests/unit/event/wincode.rs"]
mod tests;
