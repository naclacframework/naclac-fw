//! Types lab benchmark program. Every framework under `bench/types-lab` implements the same behaviour.

#![no_std]

use {instructions::*, naclac_lang::prelude::*, state::Color};

declare_id!("FGLxbmUMw7cLuh9NKDsJDvPKuyR9Yo7gELC9nFFpYFsc");

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

#[program]
pub mod types_lab_wincode_pinocchio {
    pub fn init_scalars(ctx: Context<InitScalars>) -> Result {
        scalars::init_scalars(ctx)
    }

    pub fn touch_scalars(ctx: Context<ReadScalars>) -> Result {
        scalars::touch_scalars(ctx)
    }

    pub fn touch_scalars_mut(ctx: Context<WriteScalars>) -> Result {
        scalars::touch_scalars_mut(ctx)
    }

    pub fn set_u64(ctx: Context<WriteScalars>, value: u64) -> Result {
        scalars::set_u64(ctx, value)
    }

    pub fn check_u64(ctx: Context<ReadScalars>, value: u64) -> Result {
        scalars::check_u64(ctx, value)
    }

    pub fn set_u128(ctx: Context<WriteScalars>, value: u128) -> Result {
        scalars::set_u128(ctx, value)
    }

    pub fn check_u128(ctx: Context<ReadScalars>, value: u128) -> Result {
        scalars::check_u128(ctx, value)
    }

    pub fn set_bool(ctx: Context<WriteScalars>, value: u8) -> Result {
        scalars::set_bool(ctx, value)
    }

    pub fn check_bool(ctx: Context<ReadScalars>, value: u8) -> Result {
        scalars::check_bool(ctx, value)
    }

    pub fn set_address(ctx: Context<WriteScalars>, value: Address) -> Result {
        scalars::set_address(ctx, value)
    }

    pub fn check_address(ctx: Context<ReadScalars>, value: Address) -> Result {
        scalars::check_address(ctx, value)
    }

    pub fn set_bytes(ctx: Context<WriteScalars>, value: [u8; 8]) -> Result {
        scalars::set_bytes(ctx, value)
    }

    pub fn check_bytes(ctx: Context<ReadScalars>, value: [u8; 8]) -> Result {
        scalars::check_bytes(ctx, value)
    }

    pub fn set_array(ctx: Context<WriteScalars>, value: [u16; 4]) -> Result {
        scalars::set_array(ctx, value)
    }

    pub fn check_array(ctx: Context<ReadScalars>, value: [u16; 4]) -> Result {
        scalars::check_array(ctx, value)
    }

    pub fn init_colors(ctx: Context<InitColors>) -> Result {
        colors::init_colors(ctx)
    }

    pub fn touch_colors(ctx: Context<ReadColors>) -> Result {
        colors::touch_colors(ctx)
    }

    pub fn set_color(ctx: Context<WriteColors>, color: Color) -> Result {
        colors::set_color(ctx, color)
    }

    pub fn check_color(ctx: Context<ReadColors>, color: Color) -> Result {
        colors::check_color(ctx, color)
    }

    pub fn init_actions(ctx: Context<InitActions>) -> Result {
        actions::init_actions(ctx)
    }

    pub fn touch_actions(ctx: Context<ReadActions>) -> Result {
        actions::touch_actions(ctx)
    }

    pub fn set_action(
        ctx: Context<WriteActions>,
        kind: u8,
        fee_bps: u16,
        amount: u64,
        to: Address,
    ) -> Result {
        actions::set_action(ctx, kind, fee_bps, amount, to)
    }

    pub fn check_action(
        ctx: Context<ReadActions>,
        kind: u8,
        fee_bps: u16,
        amount: u64,
        to: Address,
    ) -> Result {
        actions::check_action(ctx, kind, fee_bps, amount, to)
    }

    pub fn init_maybes(ctx: Context<InitMaybes>) -> Result {
        maybes::init_maybes(ctx)
    }

    pub fn touch_maybes(ctx: Context<ReadMaybes>) -> Result {
        maybes::touch_maybes(ctx)
    }

    pub fn set_some(ctx: Context<WriteMaybes>, value: u64) -> Result {
        maybes::set_some(ctx, value)
    }

    pub fn clear_maybe(ctx: Context<WriteMaybes>) -> Result {
        maybes::clear_maybe(ctx)
    }

    pub fn check_some(ctx: Context<ReadMaybes>, value: u64) -> Result {
        maybes::check_some(ctx, value)
    }

    pub fn check_none(ctx: Context<ReadMaybes>) -> Result {
        maybes::check_none(ctx)
    }

    pub fn init_scores(ctx: Context<InitScores>) -> Result {
        scores::init_scores(ctx)
    }

    pub fn touch_scores(ctx: Context<ReadScores>) -> Result {
        scores::touch_scores(ctx)
    }

    pub fn push_score(ctx: Context<WriteScores>, value: u64) -> Result {
        scores::push_score(ctx, value)
    }

    pub fn pop_score(ctx: Context<WriteScores>) -> Result {
        scores::pop_score(ctx)
    }

    pub fn check_scores(ctx: Context<ReadScores>, len: u8, last: u64) -> Result {
        scores::check_scores(ctx, len, last)
    }

    pub fn init_labels(ctx: Context<InitLabels>) -> Result {
        labels::init_labels(ctx)
    }

    pub fn touch_labels(ctx: Context<ReadLabels>) -> Result {
        labels::touch_labels(ctx)
    }

    pub fn set_label(ctx: Context<WriteLabels>, len: u8, text: [u8; 8]) -> Result {
        labels::set_label(ctx, len, text)
    }

    pub fn clear_label(ctx: Context<WriteLabels>) -> Result {
        labels::clear_label(ctx)
    }

    pub fn check_label(ctx: Context<ReadLabels>, len: u8, text: [u8; 8]) -> Result {
        labels::check_label(ctx, len, text)
    }

    pub fn noop(ctx: Context<Signal>) -> Result {
        signals::noop(ctx)
    }

    pub fn emit_log_event(ctx: Context<Signal>, value: u64, key: Address) -> Result {
        signals::emit_log_event(ctx, value, key)
    }

    pub fn emit_cpi_event(ctx: Context<SignalCpi>, value: u64, key: Address) -> Result {
        signals::emit_cpi_event(ctx, value, key)
    }

    pub fn init_slot(ctx: Context<InitSlot>) -> Result {
        slots::init_slot(ctx)
    }

    pub fn bump_slot(ctx: Context<BumpSlot>) -> Result {
        slots::bump_slot(ctx)
    }

    pub fn check_slot(ctx: Context<CheckSlot>, value: u64) -> Result {
        slots::check_slot(ctx, value)
    }
}
