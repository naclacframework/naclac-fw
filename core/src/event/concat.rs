//! `with_concat`, the stack join `emit_cpi!` uses to build a fixed-size event's self-CPI data.

use crate::cpi::STACK_DATA_LEN;

/// Widest self-CPI dispatch tag, matching the maximum instruction discriminator width.
pub const MAX_EVENT_CPI_TAG_LEN: usize = 8;

/// Calls `send` with `parts` joined in an `N`-byte stack buffer; panics if total exceeds `N` or
/// `STACK_DATA_LEN`.
#[inline(always)]
pub fn with_concat<const N: usize, R>(parts: &[&[u8]], send: impl FnOnce(&[u8]) -> R) -> R {
    let mut total: usize = 0;
    for part in parts {
        total = total.checked_add(part.len()).expect("event too large");
    }
    assert!(total <= const { room(N) }, "event too large");
    let mut buffer = [core::mem::MaybeUninit::<u8>::uninit(); N];
    let base = buffer.as_mut_ptr().cast::<u8>();
    let mut offset = 0;
    for part in parts {
        // SAFETY: `offset + part.len() <= total <= N`, and `part` cannot overlap the local buffer.
        unsafe { core::ptr::copy_nonoverlapping(part.as_ptr(), base.add(offset), part.len()) };
        offset += part.len();
    }
    // SAFETY: the copies above initialized exactly `buffer[..total]`.
    send(unsafe { core::slice::from_raw_parts(base, total) })
}

const fn room(buffer: usize) -> usize {
    if buffer < STACK_DATA_LEN {
        buffer
    } else {
        STACK_DATA_LEN
    }
}

#[cfg(test)]
#[path = "../../tests/unit/event/concat.rs"]
mod tests;
