use {
    crate::{errors::LabError, state::Maybes},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitMaybes<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Maybes::INIT_SPACE,
        seeds = [b"maybes", authority.key().as_ref()],
        bump
    )]
    pub maybes: Account<'info, Maybes>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ReadMaybes<'info> {
    pub authority: Signer<'info>,

    #[account(seeds = [b"maybes", authority.key().as_ref()], bump)]
    pub maybes: Account<'info, Maybes>,
}

#[derive(Accounts)]
pub struct WriteMaybes<'info> {
    pub authority: Signer<'info>,

    #[account(mut, seeds = [b"maybes", authority.key().as_ref()], bump)]
    pub maybes: Account<'info, Maybes>,
}

pub fn init_maybes(_ctx: Context<InitMaybes>) -> Result<()> {
    Ok(())
}

pub fn touch_maybes(_ctx: Context<ReadMaybes>) -> Result<()> {
    Ok(())
}

pub fn set_some(ctx: Context<WriteMaybes>, value: u64) -> Result<()> {
    ctx.accounts.maybes.maybe = Some(value);
    Ok(())
}

pub fn clear_maybe(ctx: Context<WriteMaybes>) -> Result<()> {
    ctx.accounts.maybes.maybe = None;
    Ok(())
}

pub fn check_some(ctx: Context<ReadMaybes>, value: u64) -> Result<()> {
    require!(ctx.accounts.maybes.maybe == Some(value), LabError::WrongValue);
    Ok(())
}

pub fn check_none(ctx: Context<ReadMaybes>) -> Result<()> {
    require!(ctx.accounts.maybes.maybe.is_none(), LabError::WrongValue);
    Ok(())
}
