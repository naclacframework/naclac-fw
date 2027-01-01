//! Builds event frames as `tag ++ discriminator ++ borsh(event)` in a stack buffer.

use crate::{
    cpi::{with_data, DataBuf, INLINE_DATA_LEN, STACK_DATA_LEN},
    prelude::{borsh::BorshSerialize, Result},
};

/// Max combined width of dispatch tag and discriminator (8 bytes each).
const MAX_PREFIX_BYTES: usize = 16;

#[cold]
fn encode_failed() -> ! {
    panic!("event is longer than 3072 bytes, or failed to serialize")
}

/// The stack room a frame of `T` is given, for a `T` whose encoding is never longer than it is
/// in memory.
pub const fn fixed_frame_len<T>() -> usize {
    let len = MAX_PREFIX_BYTES.saturating_add(core::mem::size_of::<T>());
    if len < STACK_DATA_LEN {
        len
    } else {
        STACK_DATA_LEN
    }
}

#[inline(always)]
fn write_frame<const N: usize, T: BorshSerialize>(
    frame: &mut DataBuf<N>,
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
) -> Result<()> {
    frame.extend_from_slice(tag);
    frame.extend_from_slice(discriminator);
    frame.write_borsh(event)
}

/// Calls `send` with `tag ++ discriminator ++ borsh(event)`, and panics if they do not fit `N`
/// bytes. A frame of `N` up to `INLINE_DATA_LEN` bytes is in the caller's own stack frame, a
/// longer one in a frame of its own.
#[inline(always)]
pub fn with_frame<const N: usize, T: BorshSerialize, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R {
    if const { N <= INLINE_DATA_LEN } {
        let mut frame = DataBuf::<N>::new();
        let written = write_frame(&mut frame, tag, discriminator, event);
        return match written.and_then(|()| frame.bytes()) {
            Ok(frame) => send(frame),
            Err(_) => encode_failed(),
        };
    }
    with_data::<N, R>(
        |frame| write_frame(frame, tag, discriminator, event),
        |frame| Ok(send(frame)),
    )
    .unwrap_or_else(|_| encode_failed())
}

/// Logs `discriminator ++ borsh(event)` as one data field.
pub fn emit<const N: usize, T: BorshSerialize>(event: &T, discriminator: &[u8]) {
    with_frame::<N, T, ()>(&[], discriminator, event, |frame| {
        crate::prelude::sol_log_data(&[frame]);
    });
}

#[cfg(test)]
#[path = "../../tests/unit/event/borsh.rs"]
mod tests;
