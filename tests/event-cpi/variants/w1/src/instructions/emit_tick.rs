use naclac_lang::prelude::*;

use crate::events::{Bulky, Ticked};

/// Shared by `emit_a`, `emit_b` and `emit_bulky`.
#[event_cpi]
#[derive(Accounts)]
pub struct EmitTick {}

pub fn emit_a(ctx: Context<EmitTick>) -> Result {
    emit_cpi!(Ticked { n: 11u64 });
    Ok(())
}

pub fn emit_b(ctx: Context<EmitTick>) -> Result {
    emit_cpi!(Ticked { n: 22u64 });
    Ok(())
}

pub fn emit_bulky(ctx: Context<EmitTick>) -> Result {
    emit_cpi!(Bulky {
        payload: [[7u8; 32]; 19]
    });
    Ok(())
}
