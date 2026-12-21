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
pub fn emit_event<T: crate::borsh::BorshSerialize>(event: &T, discriminator: &[u8]) {
    borsh::emit(event, discriminator);
}

#[cfg(feature = "wincode")]
pub fn emit_event<T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>>(
    event: &T,
    discriminator: &[u8],
) {
    wincode::emit(event, discriminator);
}

/// Calls `send` with `tag`, `discriminator`, and Wincode-encoded `event` as one contiguous slice.
#[cfg(feature = "wincode")]
pub fn with_event_frame<T, R>(
    tag: &[u8],
    discriminator: &[u8],
    event: &T,
    send: impl FnOnce(&[u8]) -> R,
) -> R
where
    T: crate::wincode::SchemaWrite<crate::wincode_config::Config, Src = T>,
{
    wincode::with_frame(tag, discriminator, event, send)
}
