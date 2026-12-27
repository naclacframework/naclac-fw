#![no_std]
use naclac_lang::prelude::*;

declare_id!("3X4YMwzg8Fxzm71wk5o1oNRvpNZGpUZxDKzTPRVVPxGA");

pub mod groups;
pub mod instructions;
pub mod state;
pub mod events;
pub mod errors;
pub mod constants;

use instructions::*;

#[program]
pub mod token_vault {
    pub fn initialize(ctx: Context<Initialize>, vault_id: u64) -> Result {
        initialize::initialize(ctx, vault_id)
    }

    pub fn deposit(ctx: Context<Deposit>, vault_id: u64, amount: u64) -> Result {
        deposit::deposit(ctx, vault_id, amount)
    }

    pub fn withdraw(ctx: Context<Withdraw>, vault_id: u64, amount: u64) -> Result {
        withdraw::withdraw(ctx, vault_id, amount)
    }
}
