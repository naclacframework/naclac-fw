use {
    crate::{errors::CounterError, events::CounterDecremented, state::Counter},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Decrement {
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

pub fn decrement(ctx: Context<Decrement>) -> Result {
    let counter = &mut ctx.accounts.counter_account;

    counter.count = counter
        .count
        .checked_sub(1)
        .ok_or(CounterError::Underflow)?;

    emit!(CounterDecremented {
        new_count: counter.count,
        timestamp: unix_timestamp()?,
    });

    Ok(())
}
