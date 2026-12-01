use naclac_lang::prelude::*;
use crate::state::CallerAuthority;

#[derive(Accounts)]
pub struct InitCallerAuthority {
    #[account(mut)]
    pub payer: Signer,

    #[account(
        init,
        payer = payer,
        seeds = CallerAuthority::seeds(),
        bump
    )]
    pub caller_authority: Account<CallerAuthority>,

    pub system_program: Program<System>,
}

pub fn init_caller_authority(ctx: Context<InitCallerAuthority>) -> Result {
    ctx.accounts.caller_authority.bump = ctx.bumps.caller_authority;
    Ok(())
}
