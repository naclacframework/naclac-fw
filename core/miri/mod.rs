//! Miri tests for the unsafe code of `naclac-core`, one module per source area. Only code that
//! runs on a host belongs here: nothing that calls a Solana syscall.

mod cpi;
mod cpi_accounts;
#[cfg(not(feature = "pinocchio"))]
mod entrypoint;
mod event;
mod pda;
