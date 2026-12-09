#![no_std]
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

pub mod events;
pub mod instructions;

use instructions::*;

// Instruction discriminators are 1 byte and the event's is 4: the two
// categories' widths are independent, and the reserved event-CPI tag takes the
// instruction width. `emit_a`, `emit_b` and `emit_bulky` share one
// `#[event_cpi]` accounts struct; `quiet` uses a struct without it.
#[program]
pub mod event_cpi_widths_borsh {
    #[discriminator = 1]
    pub fn emit_a(ctx: Context<EmitTick>) -> Result {
        emit_tick::emit_a(ctx)
    }

    #[discriminator = 2]
    pub fn emit_b(ctx: Context<EmitTick>) -> Result {
        emit_tick::emit_b(ctx)
    }

    #[discriminator = 3]
    pub fn quiet(ctx: Context<Quiet>) -> Result {
        quiet::quiet(ctx)
    }

    #[discriminator = 4]
    pub fn emit_bulky(ctx: Context<EmitTick>) -> Result {
        emit_tick::emit_bulky(ctx)
    }
}
