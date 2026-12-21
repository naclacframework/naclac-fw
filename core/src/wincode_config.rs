//! Shared `wincode` config (1-byte tag, 4-byte length). Every call site must
//! pass `CONFIG` to `wincode::config::*`, not crate-root `DefaultConfig` helpers.

#[cfg(feature = "wincode")]
pub type Config = wincode::config::Configuration<
    true,
    { wincode::config::DEFAULT_PREALLOCATION_SIZE_LIMIT },
    wincode::len::FixIntLen<u32>,
    wincode::int_encoding::LittleEndian,
    wincode::int_encoding::FixInt,
    u8,
>;

#[cfg(feature = "wincode")]
pub const CONFIG: Config = wincode::config::Configuration::default()
    .with_length_encoding::<wincode::len::FixIntLen<u32>>()
    .with_tag_encoding::<u8>();
