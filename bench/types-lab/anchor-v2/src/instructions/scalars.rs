use {
    crate::{errors::LabError, state::Scalars},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScalars {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = [b"scalars", authority.address().as_ref()],
        bump
    )]
    pub scalars: Account<Scalars>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadScalars {
    pub authority: Signer,

    #[account(seeds = [b"scalars", authority.address().as_ref()], bump)]
    pub scalars: Account<Scalars>,
}

#[derive(Accounts)]
pub struct WriteScalars {
    pub authority: Signer,

    #[account(mut, seeds = [b"scalars", authority.address().as_ref()], bump)]
    pub scalars: Account<Scalars>,
}

pub fn init_scalars(_ctx: &mut Context<InitScalars>) -> Result<()> {
    Ok(())
}

pub fn touch_scalars(_ctx: &mut Context<ReadScalars>) -> Result<()> {
    Ok(())
}

pub fn touch_scalars_mut(_ctx: &mut Context<WriteScalars>) -> Result<()> {
    Ok(())
}

pub fn set_u64(ctx: &mut Context<WriteScalars>, value: u64) -> Result<()> {
    ctx.accounts.scalars.big = PodU64::from(value);
    Ok(())
}

pub fn check_u64(ctx: &mut Context<ReadScalars>, value: u64) -> Result<()> {
    require!(ctx.accounts.scalars.big.get() == value, LabError::WrongValue);
    Ok(())
}

pub fn set_u128(ctx: &mut Context<WriteScalars>, value: u128) -> Result<()> {
    ctx.accounts.scalars.huge = PodU128::from(value);
    Ok(())
}

pub fn check_u128(ctx: &mut Context<ReadScalars>, value: u128) -> Result<()> {
    require!(ctx.accounts.scalars.huge.get() == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bool(ctx: &mut Context<WriteScalars>, value: u8) -> Result<()> {
    ctx.accounts.scalars.flag = PodBool::from(value == 1);
    Ok(())
}

pub fn check_bool(ctx: &mut Context<ReadScalars>, value: u8) -> Result<()> {
    require!(ctx.accounts.scalars.flag.get() == (value == 1), LabError::WrongValue);
    Ok(())
}

pub fn set_address(ctx: &mut Context<WriteScalars>, value: Address) -> Result<()> {
    ctx.accounts.scalars.key = value;
    Ok(())
}

pub fn check_address(ctx: &mut Context<ReadScalars>, value: Address) -> Result<()> {
    require!(ctx.accounts.scalars.key == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bytes(ctx: &mut Context<WriteScalars>, value: [u8; 8]) -> Result<()> {
    ctx.accounts.scalars.bytes = value;
    Ok(())
}

pub fn check_bytes(ctx: &mut Context<ReadScalars>, value: [u8; 8]) -> Result<()> {
    require!(ctx.accounts.scalars.bytes == value, LabError::WrongValue);
    Ok(())
}

pub fn set_array(ctx: &mut Context<WriteScalars>, value: [u16; 4]) -> Result<()> {
    ctx.accounts.scalars.array = value.map(PodU16::from);
    Ok(())
}

pub fn check_array(ctx: &mut Context<ReadScalars>, value: [u16; 4]) -> Result<()> {
    let stored = &ctx.accounts.scalars.array;
    require!(
        stored.iter().zip(value.iter()).all(|(stored, value)| stored.get() == *value),
        LabError::WrongValue
    );
    Ok(())
}
