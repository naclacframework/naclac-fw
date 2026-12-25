//! Miri tests for the unsafe code of `naclac-token`, one module per source area. Only code that
//! runs on a host belongs here: nothing that calls a Solana syscall.

mod constraints;
mod extensions;
mod layout;
