//! Escrow benchmark program. Every framework under `bench/escrow` implements the same behaviour.

#![no_std]

use quasar_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("44444444444444444444444444444444444444444444");

#[program]
mod escrow {
    use super::*;

    #[instruction(discriminator = [138, 227, 232, 77, 223, 166, 96, 197])]
    pub fn make(
        ctx: Ctx<Make>,
        id: u64,
        amount_a: u64,
        amount_b: u64,
    ) -> Result<(), ProgramError> {
        instructions::make::make(&mut ctx.accounts, id, amount_a, amount_b, &ctx.bumps)
    }

    #[instruction(discriminator = [149, 226, 52, 104, 6, 142, 230, 39])]
    pub fn take(ctx: Ctx<Take>, id: u64) -> Result<(), ProgramError> {
        instructions::take::take(&mut ctx.accounts, id, &ctx.bumps)
    }

    #[instruction(discriminator = [232, 219, 223, 41, 219, 236, 220, 190])]
    pub fn cancel(ctx: Ctx<Cancel>, id: u64) -> Result<(), ProgramError> {
        instructions::cancel::cancel(&mut ctx.accounts, id, &ctx.bumps)
    }
}
