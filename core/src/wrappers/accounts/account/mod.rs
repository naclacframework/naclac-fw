//! `Account<T>` defined once per layout feature (`borsh` on solana, `wincode`, `bytemuck`).

#[cfg(feature = "borsh")]
mod borsh_layout;
#[cfg(feature = "bytemuck")]
mod bytemuck_layout;
#[cfg(feature = "wincode")]
mod wincode_layout;

#[cfg(feature = "borsh")]
pub use borsh_layout::Account;
#[cfg(feature = "bytemuck")]
pub use bytemuck_layout::Account;
#[cfg(feature = "wincode")]
pub use wincode_layout::Account;
