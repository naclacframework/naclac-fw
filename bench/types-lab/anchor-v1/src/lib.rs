//! Types lab benchmark program. Every framework under `bench/types-lab` implements the same behaviour.

use anchor_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use {instructions::*, state::Color};

declare_id!("CK4622topF59e2inXKaW1rw799FWXrd6WJM498vGMtY7");

#[program]
pub mod types_lab {
    use super::*;

    pub fn init_scalars(ctx: Context<InitScalars>) -> Result<()> {
        instructions::scalars::init_scalars(ctx)
    }

    pub fn touch_scalars(ctx: Context<ReadScalars>) -> Result<()> {
        instructions::scalars::touch_scalars(ctx)
    }

    pub fn touch_scalars_mut(ctx: Context<WriteScalars>) -> Result<()> {
        instructions::scalars::touch_scalars_mut(ctx)
    }

    pub fn set_u64(ctx: Context<WriteScalars>, value: u64) -> Result<()> {
        instructions::scalars::set_u64(ctx, value)
    }

    pub fn check_u64(ctx: Context<ReadScalars>, value: u64) -> Result<()> {
        instructions::scalars::check_u64(ctx, value)
    }

    pub fn set_u128(ctx: Context<WriteScalars>, value: u128) -> Result<()> {
        instructions::scalars::set_u128(ctx, value)
    }

    pub fn check_u128(ctx: Context<ReadScalars>, value: u128) -> Result<()> {
        instructions::scalars::check_u128(ctx, value)
    }

    pub fn set_bool(ctx: Context<WriteScalars>, value: u8) -> Result<()> {
        instructions::scalars::set_bool(ctx, value)
    }

    pub fn check_bool(ctx: Context<ReadScalars>, value: u8) -> Result<()> {
        instructions::scalars::check_bool(ctx, value)
    }

    pub fn set_address(ctx: Context<WriteScalars>, value: Pubkey) -> Result<()> {
        instructions::scalars::set_address(ctx, value)
    }

    pub fn check_address(ctx: Context<ReadScalars>, value: Pubkey) -> Result<()> {
        instructions::scalars::check_address(ctx, value)
    }

    pub fn set_bytes(ctx: Context<WriteScalars>, value: [u8; 8]) -> Result<()> {
        instructions::scalars::set_bytes(ctx, value)
    }

    pub fn check_bytes(ctx: Context<ReadScalars>, value: [u8; 8]) -> Result<()> {
        instructions::scalars::check_bytes(ctx, value)
    }

    pub fn set_array(ctx: Context<WriteScalars>, value: [u16; 4]) -> Result<()> {
        instructions::scalars::set_array(ctx, value)
    }

    pub fn check_array(ctx: Context<ReadScalars>, value: [u16; 4]) -> Result<()> {
        instructions::scalars::check_array(ctx, value)
    }

    pub fn init_colors(ctx: Context<InitColors>) -> Result<()> {
        instructions::colors::init_colors(ctx)
    }

    pub fn touch_colors(ctx: Context<ReadColors>) -> Result<()> {
        instructions::colors::touch_colors(ctx)
    }

    pub fn set_color(ctx: Context<WriteColors>, color: Color) -> Result<()> {
        instructions::colors::set_color(ctx, color)
    }

    pub fn check_color(ctx: Context<ReadColors>, color: Color) -> Result<()> {
        instructions::colors::check_color(ctx, color)
    }

    pub fn init_actions(ctx: Context<InitActions>) -> Result<()> {
        instructions::actions::init_actions(ctx)
    }

    pub fn touch_actions(ctx: Context<ReadActions>) -> Result<()> {
        instructions::actions::touch_actions(ctx)
    }

    pub fn set_action(
        ctx: Context<WriteActions>,
        kind: u8,
        fee_bps: u16,
        amount: u64,
        to: Pubkey,
    ) -> Result<()> {
        instructions::actions::set_action(ctx, kind, fee_bps, amount, to)
    }

    pub fn check_action(
        ctx: Context<ReadActions>,
        kind: u8,
        fee_bps: u16,
        amount: u64,
        to: Pubkey,
    ) -> Result<()> {
        instructions::actions::check_action(ctx, kind, fee_bps, amount, to)
    }

    pub fn init_maybes(ctx: Context<InitMaybes>) -> Result<()> {
        instructions::maybes::init_maybes(ctx)
    }

    pub fn touch_maybes(ctx: Context<ReadMaybes>) -> Result<()> {
        instructions::maybes::touch_maybes(ctx)
    }

    pub fn set_some(ctx: Context<WriteMaybes>, value: u64) -> Result<()> {
        instructions::maybes::set_some(ctx, value)
    }

    pub fn clear_maybe(ctx: Context<WriteMaybes>) -> Result<()> {
        instructions::maybes::clear_maybe(ctx)
    }

    pub fn check_some(ctx: Context<ReadMaybes>, value: u64) -> Result<()> {
        instructions::maybes::check_some(ctx, value)
    }

    pub fn check_none(ctx: Context<ReadMaybes>) -> Result<()> {
        instructions::maybes::check_none(ctx)
    }

    pub fn init_scores(ctx: Context<InitScores>) -> Result<()> {
        instructions::scores::init_scores(ctx)
    }

    pub fn touch_scores(ctx: Context<ReadScores>) -> Result<()> {
        instructions::scores::touch_scores(ctx)
    }

    pub fn push_score(ctx: Context<WriteScores>, value: u64) -> Result<()> {
        instructions::scores::push_score(ctx, value)
    }

    pub fn pop_score(ctx: Context<WriteScores>) -> Result<()> {
        instructions::scores::pop_score(ctx)
    }

    pub fn check_scores(ctx: Context<ReadScores>, len: u8, last: u64) -> Result<()> {
        instructions::scores::check_scores(ctx, len, last)
    }

    pub fn init_labels(ctx: Context<InitLabels>) -> Result<()> {
        instructions::labels::init_labels(ctx)
    }

    pub fn touch_labels(ctx: Context<ReadLabels>) -> Result<()> {
        instructions::labels::touch_labels(ctx)
    }

    pub fn set_label(ctx: Context<WriteLabels>, len: u8, text: [u8; 8]) -> Result<()> {
        instructions::labels::set_label(ctx, len, text)
    }

    pub fn clear_label(ctx: Context<WriteLabels>) -> Result<()> {
        instructions::labels::clear_label(ctx)
    }

    pub fn check_label(ctx: Context<ReadLabels>, len: u8, text: [u8; 8]) -> Result<()> {
        instructions::labels::check_label(ctx, len, text)
    }

    pub fn noop(ctx: Context<Signal>) -> Result<()> {
        instructions::signals::noop(ctx)
    }

    pub fn emit_log_event(ctx: Context<Signal>, value: u64, key: Pubkey) -> Result<()> {
        instructions::signals::emit_log_event(ctx, value, key)
    }

    pub fn emit_cpi_event(ctx: Context<SignalCpi>, value: u64, key: Pubkey) -> Result<()> {
        instructions::signals::emit_cpi_event(ctx, value, key)
    }

    pub fn init_slot(ctx: Context<InitSlot>) -> Result<()> {
        instructions::slots::init_slot(ctx)
    }

    pub fn bump_slot(ctx: Context<BumpSlot>) -> Result<()> {
        instructions::slots::bump_slot(ctx)
    }

    pub fn check_slot(ctx: Context<CheckSlot>, value: u64) -> Result<()> {
        instructions::slots::check_slot(ctx, value)
    }
}
