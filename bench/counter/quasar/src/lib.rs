//! Counter benchmark program. Every framework under `bench/counter` implements the same behaviour.

#![no_std]

use quasar_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("1ydC12qjHawYJbjkRyz4jBwd2MAVYngKCnhT8DBsH8K");

#[program]
mod counter {
    use super::*;

    #[instruction(discriminator = [175, 175, 109, 31, 13, 152, 155, 237])]
    pub fn initialize(ctx: Ctx<Initialize>) -> Result<(), ProgramError> {
        instructions::initialize::initialize(&mut ctx.accounts)
    }

    #[instruction(discriminator = [11, 18, 104, 9, 104, 174, 59, 33])]
    pub fn increment(ctx: Ctx<Increment>) -> Result<(), ProgramError> {
        instructions::increment::increment(&mut ctx.accounts)
    }

    #[instruction(discriminator = [106, 227, 168, 59, 248, 27, 150, 101])]
    pub fn decrement(ctx: Ctx<Decrement>) -> Result<(), ProgramError> {
        instructions::decrement::decrement(&mut ctx.accounts)
    }
}
