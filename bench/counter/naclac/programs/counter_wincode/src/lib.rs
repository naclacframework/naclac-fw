//! Counter benchmark program. Behaviour is specified in `bench/counter/SPEC.md`.

#![no_std]

use {instructions::*, naclac_lang::prelude::*};

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

declare_id!("DDmzYuMpywidtCzyfR8PVjEvR4jeNKGpBjGHE419kKPZ");

#[program]
pub mod counter_wincode {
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
