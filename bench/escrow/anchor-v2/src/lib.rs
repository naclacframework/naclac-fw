//! Escrow benchmark program. Every framework under `bench/escrow` implements the same behaviour.

use anchor_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("33333333333333333333333333333333333333333333");

#[program]
pub mod escrow {
    use super::*;

    pub fn make(ctx: &mut Context<Make>, id: u64, amount_a: u64, amount_b: u64) -> Result<()> {
        instructions::make::make(ctx, id, amount_a, amount_b)
    }

    pub fn take(ctx: &mut Context<Take>, id: u64) -> Result<()> {
        instructions::take::take(ctx, id)
    }

    pub fn cancel(ctx: &mut Context<Cancel>, id: u64) -> Result<()> {
        instructions::cancel::cancel(ctx, id)
    }
}
