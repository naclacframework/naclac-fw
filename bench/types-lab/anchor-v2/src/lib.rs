//! Types lab benchmark program. Every framework under `bench/types-lab` implements the same behaviour.

use anchor_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("88888888888888888888888888888888888888888888");

#[program]
pub mod types_lab {
    use super::*;

    pub fn init_scalars(ctx: &mut Context<InitScalars>) -> Result<()> {
        instructions::scalars::init_scalars(ctx)
    }

    pub fn touch_scalars(ctx: &mut Context<ReadScalars>) -> Result<()> {
        instructions::scalars::touch_scalars(ctx)
    }

    pub fn touch_scalars_mut(ctx: &mut Context<WriteScalars>) -> Result<()> {
        instructions::scalars::touch_scalars_mut(ctx)
    }

    pub fn set_u64(ctx: &mut Context<WriteScalars>, value: u64) -> Result<()> {
        instructions::scalars::set_u64(ctx, value)
    }

    pub fn check_u64(ctx: &mut Context<ReadScalars>, value: u64) -> Result<()> {
        instructions::scalars::check_u64(ctx, value)
    }

    pub fn set_u128(ctx: &mut Context<WriteScalars>, value: u128) -> Result<()> {
        instructions::scalars::set_u128(ctx, value)
    }

    pub fn check_u128(ctx: &mut Context<ReadScalars>, value: u128) -> Result<()> {
        instructions::scalars::check_u128(ctx, value)
    }

    pub fn set_bool(ctx: &mut Context<WriteScalars>, value: u8) -> Result<()> {
        instructions::scalars::set_bool(ctx, value)
    }

    pub fn check_bool(ctx: &mut Context<ReadScalars>, value: u8) -> Result<()> {
        instructions::scalars::check_bool(ctx, value)
    }

    pub fn set_address(ctx: &mut Context<WriteScalars>, value: Address) -> Result<()> {
        instructions::scalars::set_address(ctx, value)
    }

    pub fn check_address(ctx: &mut Context<ReadScalars>, value: Address) -> Result<()> {
        instructions::scalars::check_address(ctx, value)
    }

    pub fn set_bytes(ctx: &mut Context<WriteScalars>, value: [u8; 8]) -> Result<()> {
        instructions::scalars::set_bytes(ctx, value)
    }

    pub fn check_bytes(ctx: &mut Context<ReadScalars>, value: [u8; 8]) -> Result<()> {
        instructions::scalars::check_bytes(ctx, value)
    }

    pub fn set_array(ctx: &mut Context<WriteScalars>, value: [u16; 4]) -> Result<()> {
        instructions::scalars::set_array(ctx, value)
    }

    pub fn check_array(ctx: &mut Context<ReadScalars>, value: [u16; 4]) -> Result<()> {
        instructions::scalars::check_array(ctx, value)
    }

    pub fn init_colors(ctx: &mut Context<InitColors>) -> Result<()> {
        instructions::colors::init_colors(ctx)
    }

    pub fn touch_colors(ctx: &mut Context<ReadColors>) -> Result<()> {
        instructions::colors::touch_colors(ctx)
    }

    pub fn set_color(ctx: &mut Context<WriteColors>, color: u8) -> Result<()> {
        instructions::colors::set_color(ctx, color)
    }

    pub fn check_color(ctx: &mut Context<ReadColors>, color: u8) -> Result<()> {
        instructions::colors::check_color(ctx, color)
    }

    pub fn init_scores(ctx: &mut Context<InitScores>) -> Result<()> {
        instructions::scores::init_scores(ctx)
    }

    pub fn touch_scores(ctx: &mut Context<ReadScores>) -> Result<()> {
        instructions::scores::touch_scores(ctx)
    }

    pub fn push_score(ctx: &mut Context<WriteScores>, value: u64) -> Result<()> {
        instructions::scores::push_score(ctx, value)
    }

    pub fn pop_score(ctx: &mut Context<WriteScores>) -> Result<()> {
        instructions::scores::pop_score(ctx)
    }

    pub fn check_scores(ctx: &mut Context<ReadScores>, len: u8, last: u64) -> Result<()> {
        instructions::scores::check_scores(ctx, len, last)
    }

    pub fn noop(ctx: &mut Context<Signal>) -> Result<()> {
        instructions::signals::noop(ctx)
    }

    pub fn emit_log_event(ctx: &mut Context<Signal>, value: u64, key: Address) -> Result<()> {
        instructions::signals::emit_log_event(ctx, value, key)
    }

    pub fn emit_cpi_event(ctx: &mut Context<SignalCpi>, value: u64, key: Address) -> Result<()> {
        instructions::signals::emit_cpi_event(ctx, value, key)
    }

    pub fn init_slot(ctx: &mut Context<InitSlot>) -> Result<()> {
        instructions::slots::init_slot(ctx)
    }

    pub fn bump_slot(ctx: &mut Context<BumpSlot>) -> Result<()> {
        instructions::slots::bump_slot(ctx)
    }

    pub fn check_slot(ctx: &mut Context<CheckSlot>, value: u64) -> Result<()> {
        instructions::slots::check_slot(ctx, value)
    }
}
