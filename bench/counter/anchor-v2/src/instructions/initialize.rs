use {crate::state::Counter, anchor_lang::prelude::*};

#[derive(Accounts)]
pub struct Initialize {
    #[account(mut)]
    pub payer: Signer,

    #[account(init, payer = payer, seeds = [b"counter", payer.address().as_ref()], bump)]
    pub counter_account: Account<Counter>,

    pub system_program: Program<System>,
}

pub fn initialize(ctx: &mut Context<Initialize>) -> Result<()> {
    let counter = &mut ctx.accounts.counter_account;

    counter.authority = *ctx.accounts.payer.address();
    counter.count = PodU64::from(0u64);

    Ok(())
}
