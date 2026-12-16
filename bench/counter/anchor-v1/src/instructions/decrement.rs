use {
    crate::{errors::CounterError, events::CounterDecremented, state::Counter},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Decrement<'info> {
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

pub fn decrement(ctx: Context<Decrement>) -> Result<()> {
    let counter = &mut ctx.accounts.counter_account;

    counter.count = counter
        .count
        .checked_sub(1)
        .ok_or(CounterError::Underflow)?;

    emit!(CounterDecremented {
        new_count: counter.count,
        timestamp: Clock::get()?.unix_timestamp,
    });

    Ok(())
}
