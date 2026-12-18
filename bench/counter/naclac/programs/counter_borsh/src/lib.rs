//! Counter benchmark program. Every framework under `bench/counter` implements the same behaviour.

#![no_std]

use {instructions::*, naclac_lang::prelude::*};

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

declare_id!("BKPVSL9FUrPfdEzdiXQxyzgS46ktA1YYGVo52o3g2k1");

#[program]
pub mod counter_borsh {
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
