#![no_std]
use naclac_lang::prelude::*;

declare_id!("Gr793zMbshUFpiC3GwbMGZk2rJnTDeUZz1C878kBVCWx");

pub mod state;
pub mod instructions;
pub mod systems;
pub mod events;
pub mod errors;
pub mod constants;

use instructions::*;

#[program]
pub mod git {
    pub fn initialize(ctx: Context<Initialize>) -> Result {
        initialize::initialize(ctx)
    }

    pub fn increment(ctx: Context<Increment>) -> Result {
        increment::increment(ctx)
    }
}
