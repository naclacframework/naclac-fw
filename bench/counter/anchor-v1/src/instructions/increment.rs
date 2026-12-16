use {
    crate::{errors::CounterError, events::CounterIncremented, state::Counter},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Increment<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"counter", authority.key().as_ref()],
        bump,
        has_one = authority @ CounterError::Unauthorized,
    )]
    pub counter_account: Account<'info, Counter>,
}

pub fn increment(ctx: Context<Increment>) -> Result<()> {
    let counter = &mut ctx.accounts.counter_account;

    counter.count = counter
        .count
        .checked_add(1)
        .ok_or(CounterError::Overflow)?;

    emit!(CounterIncremented {
        new_count: counter.count,
        timestamp: Clock::get()?.unix_timestamp,
    });

    Ok(())
}
