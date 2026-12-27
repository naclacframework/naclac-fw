//! Account sets that several instructions validate the same way.

pub mod admin_pool;
pub mod bet_payout;
pub mod bettor;
pub mod delegation;
pub mod magic_context;
pub mod permission;
pub mod pool_vault;

pub use {
    admin_pool::*, bet_payout::*, bettor::*, delegation::*, magic_context::*, permission::*,
    pool_vault::*,
};
