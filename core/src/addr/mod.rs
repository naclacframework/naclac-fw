//! The `Address` type of each runtime, the well-known program IDs, and the byte accessors the
//! seed and PDA code share.

#[cfg(feature = "pinocchio")]
mod pinocchio;
mod program_ids;

#[cfg(feature = "pinocchio")]
pub use self::pinocchio::Address;
pub use program_ids::{
    ASSOCIATED_TOKEN_PROGRAM_ID, RENT_SYSVAR_ID, SYSTEM_PROGRAM_ID, TOKEN_2022_PROGRAM_ID,
    TOKEN_PROGRAM_ID,
};
#[cfg(not(feature = "pinocchio"))]
pub use solana_address::Address;

#[cfg(not(feature = "pinocchio"))]
pub(crate) const fn address_bytes(address: &Address) -> &[u8; 32] {
    address.as_array()
}

#[cfg(feature = "pinocchio")]
pub(crate) const fn address_bytes(address: &Address) -> &[u8; 32] {
    &address.0
}

#[cfg(not(feature = "pinocchio"))]
pub(crate) const fn address_from_bytes(bytes: [u8; 32]) -> Address {
    Address::new_from_array(bytes)
}

#[cfg(feature = "pinocchio")]
pub(crate) const fn address_from_bytes(bytes: [u8; 32]) -> Address {
    Address(bytes)
}
