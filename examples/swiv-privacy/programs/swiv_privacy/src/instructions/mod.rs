//! Instruction handlers and their account structs, one file per instruction.

pub mod admin;
pub mod magicblock;
pub mod pool;

pub use {admin::*, magicblock::*, pool::*};
