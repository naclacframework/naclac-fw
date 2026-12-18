use {
    crate::{errors::LabError, state::Scalars},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScalars<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Scalars::INIT_SPACE,
        seeds = [b"scalars", authority.key().as_ref()],
        bump
    )]
    pub scalars: Account<'info, Scalars>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ReadScalars<'info> {
    pub authority: Signer<'info>,

    #[account(seeds = [b"scalars", authority.key().as_ref()], bump)]
    pub scalars: Account<'info, Scalars>,
}

#[derive(Accounts)]
pub struct WriteScalars<'info> {
    pub authority: Signer<'info>,

    #[account(mut, seeds = [b"scalars", authority.key().as_ref()], bump)]
    pub scalars: Account<'info, Scalars>,
}

pub fn init_scalars(_ctx: Context<InitScalars>) -> Result<()> {
    Ok(())
}

pub fn touch_scalars(_ctx: Context<ReadScalars>) -> Result<()> {
    Ok(())
}

pub fn touch_scalars_mut(_ctx: Context<WriteScalars>) -> Result<()> {
    Ok(())
}

pub fn set_u64(ctx: Context<WriteScalars>, value: u64) -> Result<()> {
    ctx.accounts.scalars.big = value;
    Ok(())
}

pub fn check_u64(ctx: Context<ReadScalars>, value: u64) -> Result<()> {
    require!(ctx.accounts.scalars.big == value, LabError::WrongValue);
    Ok(())
}

pub fn set_u128(ctx: Context<WriteScalars>, value: u128) -> Result<()> {
    ctx.accounts.scalars.huge = value;
    Ok(())
}

pub fn check_u128(ctx: Context<ReadScalars>, value: u128) -> Result<()> {
    require!(ctx.accounts.scalars.huge == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bool(ctx: Context<WriteScalars>, value: u8) -> Result<()> {
    ctx.accounts.scalars.flag = value == 1;
    Ok(())
}

pub fn check_bool(ctx: Context<ReadScalars>, value: u8) -> Result<()> {
    require!(ctx.accounts.scalars.flag == (value == 1), LabError::WrongValue);
    Ok(())
}

pub fn set_address(ctx: Context<WriteScalars>, value: Pubkey) -> Result<()> {
    ctx.accounts.scalars.key = value;
    Ok(())
}

pub fn check_address(ctx: Context<ReadScalars>, value: Pubkey) -> Result<()> {
    require!(ctx.accounts.scalars.key == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bytes(ctx: Context<WriteScalars>, value: [u8; 8]) -> Result<()> {
    ctx.accounts.scalars.bytes = value;
    Ok(())
}

pub fn check_bytes(ctx: Context<ReadScalars>, value: [u8; 8]) -> Result<()> {
    require!(ctx.accounts.scalars.bytes == value, LabError::WrongValue);
    Ok(())
}

pub fn set_array(ctx: Context<WriteScalars>, value: [u16; 4]) -> Result<()> {
    ctx.accounts.scalars.array = value;
    Ok(())
}

pub fn check_array(ctx: Context<ReadScalars>, value: [u16; 4]) -> Result<()> {
    require!(ctx.accounts.scalars.array == value, LabError::WrongValue);
    Ok(())
}
