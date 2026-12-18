//! Counter benchmark program. Every framework under `bench/counter` implements the same behaviour.

#![no_std]

use {instructions::*, naclac_lang::prelude::*};

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

declare_id!("3ssHbWJWpTnjkVjycjTecdnfSN4STz3iENDdLw8o6gdM");

#[program]
pub mod counter {
    pub fn initialize(ctx: Context<Initialize>) -> Result {
        initialize::initialize(ctx)
    }

    pub fn increment(ctx: Context<Increment>) -> Result {
        increment::increment(ctx)
    }

    pub fn decrement(ctx: Context<Decrement>) -> Result {
        decrement::decrement(ctx)
    }
}
