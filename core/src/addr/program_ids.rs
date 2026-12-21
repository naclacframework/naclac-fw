//! The addresses of the programs naclac wraps, on each runtime.

use super::Address;

#[cfg(not(feature = "pinocchio"))]
pub use solana_system_interface::program::ID as SYSTEM_PROGRAM_ID;

#[cfg(not(feature = "pinocchio"))]
pub const ASSOCIATED_TOKEN_PROGRAM_ID: Address =
    solana_address::address!("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
#[cfg(not(feature = "pinocchio"))]
pub const TOKEN_PROGRAM_ID: Address =
    solana_address::address!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
#[cfg(not(feature = "pinocchio"))]
pub const TOKEN_2022_PROGRAM_ID: Address =
    solana_address::address!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
#[cfg(not(feature = "pinocchio"))]
pub const RENT_SYSVAR_ID: Address =
    solana_address::address!("SysvarRent111111111111111111111111111111111");

// SAFETY: `pinocchio_system::ID` is a pinocchio `Address`, a transparent `[u8; 32]` like ours.
#[cfg(feature = "pinocchio")]
pub const SYSTEM_PROGRAM_ID: Address = unsafe { core::mem::transmute(::pinocchio_system::ID) };

#[cfg(feature = "pinocchio")]
pub const TOKEN_PROGRAM_ID: Address = unsafe {
    core::mem::transmute(::pinocchio::address::address!(
        "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
    ))
};

#[cfg(feature = "pinocchio")]
pub const TOKEN_2022_PROGRAM_ID: Address = unsafe {
    core::mem::transmute(::pinocchio::address::address!(
        "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"
    ))
};

#[cfg(feature = "pinocchio")]
pub const ASSOCIATED_TOKEN_PROGRAM_ID: Address = unsafe {
    core::mem::transmute(::pinocchio::address::address!(
        "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"
    ))
};

#[cfg(feature = "pinocchio")]
pub const RENT_SYSVAR_ID: Address = unsafe {
    core::mem::transmute(::pinocchio::address::address!(
        "SysvarRent111111111111111111111111111111111"
    ))
};
