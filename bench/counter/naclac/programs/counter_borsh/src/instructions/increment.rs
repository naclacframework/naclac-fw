use {
    crate::{errors::CounterError, events::CounterIncremented, state::Counter},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Increment {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        seeds = Counter::seeds(authority.address()),
        bump,
        authority = authority @ CounterError::Unauthorized
    )]
    pub counter_account: Account<Counter>,
}

pub fn increment(ctx: Context<Increment>) -> Result {
    let counter = &mut ctx.accounts.counter_account;

    counter.count = counter
        .count
        .checked_add(1)
        .ok_or(CounterError::Overflow)?;

    emit!(CounterIncremented {
        new_count: counter.count,
        timestamp: unix_timestamp()?,
    });

    Ok(())
}
