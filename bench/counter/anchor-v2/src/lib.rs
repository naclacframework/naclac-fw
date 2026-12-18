//! Counter benchmark program. Every framework under `bench/counter` implements the same behaviour.

use anchor_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("66666666666666666666666666666666666666666666");

#[program]
pub mod counter {
    use super::*;

    pub fn initialize(ctx: &mut Context<Initialize>) -> Result<()> {
        instructions::initialize::initialize(ctx)
    }

    pub fn increment(ctx: &mut Context<Increment>) -> Result<()> {
        instructions::increment::increment(ctx)
    }

    pub fn decrement(ctx: &mut Context<Decrement>) -> Result<()> {
        instructions::decrement::decrement(ctx)
    }
}
