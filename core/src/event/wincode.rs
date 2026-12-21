//! Builds event frames as `tag ++ discriminator ++ wincode(event)`. Fixed-size events fitting
//! `MAX_FRAME_BYTES` use the stack; dynamic events use one heap allocation.

use {
    crate::{
        prelude::wincode::{self, SchemaWrite, TypeMeta},
        wincode_config::{Config, CONFIG},
    },
    core::marker::PhantomData,
};

const MAX_FRAME_BYTES: usize = 1024;

/// Max combined width of dispatch tag and discriminator (8 bytes each).
const MAX_PREFIX_BYTES: usize = 16;

#[cold]
fn encode_failed() -> ! {
    panic!("event serialization is infallible for all currently-supported field types")
}

struct Framing<T>(PhantomData<T>);

impl<T: SchemaWrite<Config, Src = T>> Framing<T> {
    /// True when `T` has a fixed encoded size that fits in `MAX_FRAME_BYTES`.
    const ON_STACK: bool = match <T as SchemaWrite<Config>>::TYPE_META {
        TypeMeta::Static { size, .. } => size <= MAX_FRAME_BYTES - MAX_PREFIX_BYTES,
        _ => false,
    };
}

/// Logs `discriminator` followed by Wincode-encoded `event` as a single data field.
#[inline(never)]
pub fn emit<T: SchemaWrite<Config, Src = T>>(event: &T, discriminator: &[u8]) {
    with_frame(&[], discriminator, event, |frame| {
        crate::prelude::sol_log_data(&[frame]);
    });
}

/// Calls `send` with `tag ++ discriminator ++ wincode(event)`. Panics with a static message on
/// failure so `WriteError: Debug` does not pull formatting machinery into the program.
pub fn with_frame<T: SchemaWrite<Config, Src = T>, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R {
    if Framing::<T>::ON_STACK {
        let mut buffer = [0u8; MAX_FRAME_BYTES];
        let Some(frame) = encode(event, tag, discriminator, &mut buffer) else {
            encode_failed()
        };
        send(frame)
    } else {
        let payload_len =
            wincode::config::serialized_size(event, CONFIG).unwrap_or_else(|_| encode_failed());
        let mut data = crate::prelude::Vec::with_capacity(
            tag.len()
                .saturating_add(discriminator.len())
                .saturating_add(payload_len as usize),
        );
        data.extend_from_slice(tag);
        data.extend_from_slice(discriminator);
        wincode::config::serialize_into(&mut data, event, CONFIG)
            .unwrap_or_else(|_| encode_failed());
        send(&data)
    }
}

/// Writes `tag ++ discriminator ++ wincode(event)` into `buffer`, returning `None` on failure.
fn encode<'a, T: SchemaWrite<Config, Src = T>>(
    event: &T,
    tag: &[u8],
    discriminator: &[u8],
    buffer: &'a mut [u8],
) -> Option<&'a [u8]> {
    let mut rest: &mut [u8] = &mut *buffer;
    for part in [tag, discriminator] {
        let (head, tail) = core::mem::take(&mut rest).split_at_mut_checked(part.len())?;
        for (slot, byte) in head.iter_mut().zip(part) {
            *slot = *byte;
        }
        rest = tail;
    }
    let payload_len =
        usize::try_from(wincode::config::serialized_size(event, CONFIG).ok()?).ok()?;
    let payload = rest.get_mut(..payload_len)?;
    wincode::config::serialize_into(payload, event, CONFIG).ok()?;
    buffer.get(
        ..tag
            .len()
            .saturating_add(discriminator.len())
            .saturating_add(payload_len),
    )
}

#[cfg(test)]
#[path = "../../tests/unit/event/wincode.rs"]
mod tests;
