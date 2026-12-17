use {
    crate::{errors::LabError, state::Maybes},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitMaybes {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = Maybes::seeds(authority.address()),
        bump
    )]
    pub maybes: Account<Maybes>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadMaybes {
    pub authority: Signer,

    #[account(seeds = Maybes::seeds(authority.address()), bump)]
    pub maybes: Account<Maybes>,
}

#[derive(Accounts)]
pub struct WriteMaybes {
    pub authority: Signer,

    #[account(mut, seeds = Maybes::seeds(authority.address()), bump)]
    pub maybes: Account<Maybes>,
}

pub fn init_maybes(_ctx: Context<InitMaybes>) -> Result {
    Ok(())
}

pub fn touch_maybes(_ctx: Context<ReadMaybes>) -> Result {
    Ok(())
}

pub fn set_some(ctx: Context<WriteMaybes>, value: u64) -> Result {
    ctx.accounts.maybes.maybe.set(Some(value));
    Ok(())
}

pub fn clear_maybe(ctx: Context<WriteMaybes>) -> Result {
    ctx.accounts.maybes.maybe.set(None);
    Ok(())
}

pub fn check_some(ctx: Context<ReadMaybes>, value: u64) -> Result {
    require!(ctx.accounts.maybes.maybe.get() == Some(value), LabError::WrongValue);
    Ok(())
}

pub fn check_none(ctx: Context<ReadMaybes>) -> Result {
    require!(ctx.accounts.maybes.maybe.get().is_none(), LabError::WrongValue);
    Ok(())
}
