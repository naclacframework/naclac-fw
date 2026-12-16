use {
    crate::{errors::CounterError, events::CounterIncremented, state::Counter},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Increment {
    #[account(mut, address = counter_account.authority @ CounterError::Unauthorized)]
    pub authority: Signer,

    #[account(mut, seeds = [b"counter", authority.address().as_ref()], bump)]
    pub counter_account: Account<Counter>,
}

pub fn increment(ctx: &mut Context<Increment>) -> Result<()> {
    let counter = &mut ctx.accounts.counter_account;

    let count = counter
        .count
        .checked_add(1u64)
        .ok_or(CounterError::Overflow)?;
    counter.count = count;

    emit!(CounterIncremented {
        new_count: count.get(),
        timestamp: Clock::get()?.unix_timestamp,
    });

    Ok(())
}
