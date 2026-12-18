use {
    crate::{errors::LabError, state::Scalars},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScalars {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = Scalars::seeds(authority.address()),
        bump
    )]
    pub scalars: Account<Scalars>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadScalars {
    pub authority: Signer,

    #[account(seeds = Scalars::seeds(authority.address()), bump)]
    pub scalars: Account<Scalars>,
}

#[derive(Accounts)]
pub struct WriteScalars {
    pub authority: Signer,

    #[account(mut, seeds = Scalars::seeds(authority.address()), bump)]
    pub scalars: Account<Scalars>,
}

pub fn init_scalars(_ctx: Context<InitScalars>) -> Result {
    Ok(())
}

pub fn touch_scalars(_ctx: Context<ReadScalars>) -> Result {
    Ok(())
}

pub fn touch_scalars_mut(_ctx: Context<WriteScalars>) -> Result {
    Ok(())
}

pub fn set_u64(ctx: Context<WriteScalars>, value: u64) -> Result {
    ctx.accounts.scalars.big = value;
    Ok(())
}

pub fn check_u64(ctx: Context<ReadScalars>, value: u64) -> Result {
    require!(ctx.accounts.scalars.big == value, LabError::WrongValue);
    Ok(())
}

pub fn set_u128(ctx: Context<WriteScalars>, value: u128) -> Result {
    ctx.accounts.scalars.huge = value;
    Ok(())
}

pub fn check_u128(ctx: Context<ReadScalars>, value: u128) -> Result {
    require!(ctx.accounts.scalars.huge == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bool(ctx: Context<WriteScalars>, value: u8) -> Result {
    ctx.accounts.scalars.flag = Bool::new(value == 1);
    Ok(())
}

pub fn check_bool(ctx: Context<ReadScalars>, value: u8) -> Result {
    require!(bool::from(ctx.accounts.scalars.flag) == (value == 1), LabError::WrongValue);
    Ok(())
}

pub fn set_address(ctx: Context<WriteScalars>, value: Address) -> Result {
    ctx.accounts.scalars.key = value;
    Ok(())
}

pub fn check_address(ctx: Context<ReadScalars>, value: Address) -> Result {
    require!(ctx.accounts.scalars.key == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bytes(ctx: Context<WriteScalars>, value: [u8; 8]) -> Result {
    ctx.accounts.scalars.bytes = value;
    Ok(())
}

pub fn check_bytes(ctx: Context<ReadScalars>, value: [u8; 8]) -> Result {
    let stored = ctx.accounts.scalars.bytes;
    require!(stored == value, LabError::WrongValue);
    Ok(())
}

pub fn set_array(ctx: Context<WriteScalars>, value: [u16; 4]) -> Result {
    ctx.accounts.scalars.array = value;
    Ok(())
}

pub fn check_array(ctx: Context<ReadScalars>, value: [u16; 4]) -> Result {
    let stored = ctx.accounts.scalars.array;
    require!(stored == value, LabError::WrongValue);
    Ok(())
}
