//! `InterfaceAccount<T>`: accepts any owner in `T::OWNERS`. Distinct from `Account<T>` because
//! a type alias cannot replace `T::validate_account`'s single-owner check.

#[cfg(feature = "borsh")]
mod borsh_layout;
#[cfg(feature = "bytemuck")]
mod bytemuck_layout;
#[cfg(any(feature = "borsh", feature = "bytemuck", feature = "wincode"))]
mod owner_check;
#[cfg(feature = "wincode")]
mod wincode_layout;

#[cfg(feature = "borsh")]
pub use borsh_layout::InterfaceAccount;
#[cfg(feature = "bytemuck")]
pub use bytemuck_layout::InterfaceAccount;
#[cfg(feature = "wincode")]
pub use wincode_layout::InterfaceAccount;
