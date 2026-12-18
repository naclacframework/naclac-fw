//! Types lab benchmark program. Every framework under `bench/types-lab` implements the same behaviour.

#![no_std]

use quasar_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use {instructions::*, state::Color};

declare_id!("7KQWb3hj7kg4PvBZSovvMuTPfimcquFoMxNSrTMXezgh");

#[cfg(target_os = "solana")]
#[no_mangle]
extern "C" fn abort() -> ! {
    quasar_lang::abort_program()
}

#[program]
mod quasar_types_lab {
    use super::*;

    #[instruction(discriminator = [160, 156, 11, 118, 65, 202, 66, 226])]
    pub fn init_scalars(ctx: Ctx<InitScalars>) -> Result<(), ProgramError> {
        instructions::scalars::init_scalars(&mut ctx.accounts)
    }

    #[instruction(discriminator = [142, 205, 144, 188, 129, 5, 222, 251])]
    pub fn touch_scalars(ctx: Ctx<ReadScalars>) -> Result<(), ProgramError> {
        instructions::scalars::touch_scalars(&mut ctx.accounts)
    }

    #[instruction(discriminator = [41, 251, 75, 101, 76, 102, 113, 33])]
    pub fn touch_scalars_mut(ctx: Ctx<WriteScalars>) -> Result<(), ProgramError> {
        instructions::scalars::touch_scalars_mut(&mut ctx.accounts)
    }

    #[instruction(discriminator = [26, 226, 4, 179, 44, 153, 149, 244])]
    pub fn set_u64(ctx: Ctx<WriteScalars>, value: u64) -> Result<(), ProgramError> {
        instructions::scalars::set_u64(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [242, 27, 137, 157, 88, 52, 30, 98])]
    pub fn check_u64(ctx: Ctx<ReadScalars>, value: u64) -> Result<(), ProgramError> {
        instructions::scalars::check_u64(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [83, 181, 206, 202, 76, 170, 67, 95])]
    pub fn set_u128(ctx: Ctx<WriteScalars>, value: u128) -> Result<(), ProgramError> {
        instructions::scalars::set_u128(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [42, 189, 142, 213, 110, 86, 156, 128])]
    pub fn check_u128(ctx: Ctx<ReadScalars>, value: u128) -> Result<(), ProgramError> {
        instructions::scalars::check_u128(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [58, 0, 227, 92, 31, 212, 228, 150])]
    pub fn set_bool(ctx: Ctx<WriteScalars>, value: u8) -> Result<(), ProgramError> {
        instructions::scalars::set_bool(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [161, 130, 90, 252, 95, 199, 61, 24])]
    pub fn check_bool(ctx: Ctx<ReadScalars>, value: u8) -> Result<(), ProgramError> {
        instructions::scalars::check_bool(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [95, 75, 31, 237, 229, 168, 188, 44])]
    pub fn set_address(ctx: Ctx<WriteScalars>, value: Address) -> Result<(), ProgramError> {
        instructions::scalars::set_address(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [59, 51, 114, 147, 41, 214, 123, 101])]
    pub fn check_address(ctx: Ctx<ReadScalars>, value: Address) -> Result<(), ProgramError> {
        instructions::scalars::check_address(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [146, 92, 35, 115, 63, 78, 180, 212])]
    pub fn set_bytes(ctx: Ctx<WriteScalars>, value: [u8; 8]) -> Result<(), ProgramError> {
        instructions::scalars::set_bytes(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [7, 133, 215, 95, 243, 147, 84, 221])]
    pub fn check_bytes(ctx: Ctx<ReadScalars>, value: [u8; 8]) -> Result<(), ProgramError> {
        instructions::scalars::check_bytes(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [194, 202, 81, 143, 191, 232, 225, 41])]
    pub fn init_colors(ctx: Ctx<InitColors>) -> Result<(), ProgramError> {
        instructions::colors::init_colors(&mut ctx.accounts)
    }

    #[instruction(discriminator = [246, 117, 162, 219, 209, 69, 242, 91])]
    pub fn touch_colors(ctx: Ctx<ReadColors>) -> Result<(), ProgramError> {
        instructions::colors::touch_colors(&mut ctx.accounts)
    }

    #[instruction(discriminator = [198, 228, 75, 91, 242, 20, 189, 38])]
    pub fn set_color(ctx: Ctx<WriteColors>, color: Color) -> Result<(), ProgramError> {
        instructions::colors::set_color(&mut ctx.accounts, color)
    }

    #[instruction(discriminator = [108, 166, 185, 5, 89, 60, 9, 25])]
    pub fn check_color(ctx: Ctx<ReadColors>, color: Color) -> Result<(), ProgramError> {
        instructions::colors::check_color(&mut ctx.accounts, color)
    }

    #[instruction(discriminator = [68, 58, 156, 33, 162, 245, 195, 161])]
    pub fn init_maybes(ctx: Ctx<InitMaybes>) -> Result<(), ProgramError> {
        instructions::maybes::init_maybes(&mut ctx.accounts)
    }

    #[instruction(discriminator = [66, 96, 41, 97, 157, 191, 241, 63])]
    pub fn touch_maybes(ctx: Ctx<ReadMaybes>) -> Result<(), ProgramError> {
        instructions::maybes::touch_maybes(&mut ctx.accounts)
    }

    #[instruction(discriminator = [150, 196, 81, 149, 24, 161, 219, 155])]
    pub fn set_some(ctx: Ctx<WriteMaybes>, value: u64) -> Result<(), ProgramError> {
        instructions::maybes::set_some(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [127, 72, 236, 200, 125, 24, 203, 65])]
    pub fn clear_maybe(ctx: Ctx<WriteMaybes>) -> Result<(), ProgramError> {
        instructions::maybes::clear_maybe(&mut ctx.accounts)
    }

    #[instruction(discriminator = [246, 226, 226, 150, 235, 86, 224, 12])]
    pub fn check_some(ctx: Ctx<ReadMaybes>, value: u64) -> Result<(), ProgramError> {
        instructions::maybes::check_some(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [174, 254, 90, 229, 81, 145, 254, 255])]
    pub fn check_none(ctx: Ctx<ReadMaybes>) -> Result<(), ProgramError> {
        instructions::maybes::check_none(&mut ctx.accounts)
    }

    #[instruction(discriminator = [218, 49, 203, 17, 214, 201, 198, 152])]
    pub fn init_scores(ctx: Ctx<InitScores>) -> Result<(), ProgramError> {
        instructions::scores::init_scores(&mut ctx.accounts)
    }

    #[instruction(discriminator = [42, 219, 83, 175, 29, 214, 5, 105])]
    pub fn touch_scores(ctx: Ctx<ReadScores>) -> Result<(), ProgramError> {
        instructions::scores::touch_scores(&mut ctx.accounts)
    }

    #[instruction(discriminator = [120, 202, 49, 202, 248, 49, 1, 168])]
    pub fn push_score(ctx: Ctx<WriteScores>, value: u64) -> Result<(), ProgramError> {
        instructions::scores::push_score(&mut ctx.accounts, value)
    }

    #[instruction(discriminator = [171, 108, 35, 253, 232, 234, 96, 182])]
    pub fn pop_score(ctx: Ctx<WriteScores>) -> Result<(), ProgramError> {
        instructions::scores::pop_score(&mut ctx.accounts)
    }

    #[instruction(discriminator = [40, 92, 16, 187, 55, 242, 8, 164])]
    pub fn check_scores(ctx: Ctx<ReadScores>, len: u8, last: u64) -> Result<(), ProgramError> {
        instructions::scores::check_scores(&mut ctx.accounts, len, last)
    }

    #[instruction(discriminator = [134, 127, 23, 188, 56, 43, 187, 246])]
    pub fn init_labels(ctx: Ctx<InitLabels>) -> Result<(), ProgramError> {
        instructions::labels::init_labels(&mut ctx.accounts)
    }

    #[instruction(discriminator = [253, 171, 69, 44, 15, 225, 45, 245])]
    pub fn touch_labels(ctx: Ctx<ReadLabels>) -> Result<(), ProgramError> {
        instructions::labels::touch_labels(&mut ctx.accounts)
    }

    #[instruction(discriminator = [73, 237, 115, 116, 255, 219, 9, 17])]
    pub fn set_label(
        ctx: Ctx<WriteLabels>,
        len: u8,
        text: [u8; 8],
    ) -> Result<(), ProgramError> {
        instructions::labels::set_label(&mut ctx.accounts, len, text)
    }

    #[instruction(discriminator = [26, 64, 134, 172, 0, 171, 76, 234])]
    pub fn clear_label(ctx: Ctx<WriteLabels>) -> Result<(), ProgramError> {
        instructions::labels::clear_label(&mut ctx.accounts)
    }

    #[instruction(discriminator = [182, 175, 75, 115, 222, 11, 52, 180])]
    pub fn check_label(
        ctx: Ctx<ReadLabels>,
        len: u8,
        text: [u8; 8],
    ) -> Result<(), ProgramError> {
        instructions::labels::check_label(&mut ctx.accounts, len, text)
    }

    #[instruction(discriminator = [9, 178, 13, 115, 129, 35, 237, 102])]
    pub fn noop(ctx: Ctx<Signal>) -> Result<(), ProgramError> {
        instructions::signals::noop(&mut ctx.accounts)
    }

    #[instruction(discriminator = [31, 121, 195, 54, 192, 245, 4, 200])]
    pub fn emit_log_event(
        ctx: Ctx<Signal>,
        value: u64,
        key: Address,
    ) -> Result<(), ProgramError> {
        instructions::signals::emit_log_event(&mut ctx.accounts, value, key)
    }

    #[instruction(discriminator = [249, 220, 121, 20, 110, 110, 78, 6])]
    pub fn emit_cpi_event(
        ctx: Ctx<SignalCpi>,
        value: u64,
        key: Address,
    ) -> Result<(), ProgramError> {
        instructions::signals::emit_cpi_event(&mut ctx.accounts, value, key)
    }

    #[instruction(discriminator = [197, 55, 186, 36, 93, 96, 225, 37])]
    pub fn init_slot(ctx: Ctx<InitSlot>) -> Result<(), ProgramError> {
        instructions::slots::init_slot(&mut ctx.accounts)
    }

    #[instruction(discriminator = [178, 125, 188, 67, 4, 158, 110, 153])]
    pub fn bump_slot(ctx: Ctx<BumpSlot>) -> Result<(), ProgramError> {
        instructions::slots::bump_slot(&mut ctx.accounts)
    }

    #[instruction(discriminator = [12, 92, 254, 148, 136, 195, 252, 186])]
    pub fn check_slot(ctx: Ctx<CheckSlot>, value: u64) -> Result<(), ProgramError> {
        instructions::slots::check_slot(&mut ctx.accounts, value)
    }
}
