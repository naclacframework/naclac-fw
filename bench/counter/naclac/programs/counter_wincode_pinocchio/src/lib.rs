//! Counter benchmark program. Every framework under `bench/counter` implements the same behaviour.

#![no_std]

use {instructions::*, naclac_lang::prelude::*};

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

declare_id!("2RwdRpkAspLvMXSs2me1BnbHWLerUuvR9i11TuUfT8XF");

#[program]
pub mod counter_wincode_pinocchio {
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
