//! Event emission: the runtime helpers behind `#[event]`'s generated `emit` and `emit_cpi!`.

#[cfg(feature = "borsh")]
mod borsh;
mod concat;
mod cpi;
mod frame;
#[cfg(feature = "wincode")]
mod wincode;

pub use {
    concat::{with_concat, MAX_EVENT_CPI_TAG_LEN},
    cpi::{emit_cpi, EventCpiPayload},
    frame::EventFrame,
};

#[cfg(feature = "borsh")]
pub use borsh::fixed_frame_len;

/// Logs `discriminator` and Borsh-encoded `event`. `N` is the stack room of its frame: the
/// event's [`fixed_frame_len`], or `STACK_DATA_LEN` where its length is known only at run time.
#[cfg(feature = "borsh")]
pub fn emit_event<const N: usize, T: crate::borsh::BorshSerialize>(
    event: &T,
    discriminator: &[u8],
) {
    borsh::emit::<N, T>(event, discriminator);
}

/// Calls `send` with `tag`, `discriminator`, and Borsh-encoded `event` as one contiguous slice;
/// `N` is as for [`emit_event`].
#[cfg(feature = "borsh")]
#[inline(always)]
pub fn with_event_frame<const N: usize, T: crate::borsh::BorshSerialize, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R {
    borsh::with_frame::<N, T, R>(tag, discriminator, event, send)
}

#[cfg(feature = "wincode")]
pub use wincode::frame_len;

/// Logs `discriminator` and Wincode-encoded `event`; `N` is the event's [`frame_len`].
#[cfg(feature = "wincode")]
pub fn emit_event<const N: usize, T>(event: &T, discriminator: &[u8])
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    wincode::emit::<N, T>(event, discriminator);
}

/// Calls `send` with `tag`, `discriminator`, and Wincode-encoded `event` as one contiguous slice;
/// `N` is the event's [`frame_len`].
#[cfg(feature = "wincode")]
#[inline(always)]
pub fn with_event_frame<const N: usize, T, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    wincode::with_frame::<N, T, R>(tag, discriminator, event, send)
}
