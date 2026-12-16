use {crate::state::Counter, anchor_lang::prelude::*};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        init,
        payer = payer,
        space = 8 + 8 + 32,
        seeds = [b"counter", payer.key().as_ref()],
        bump,
    )]
    pub counter_account: Account<'info, Counter>,

    pub system_program: Program<'info, System>,
}

pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
    let counter = &mut ctx.accounts.counter_account;

    counter.authority = ctx.accounts.payer.key();
    counter.count = 0;

    Ok(())
}
