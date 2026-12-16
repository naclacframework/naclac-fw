use {
    crate::{errors::CounterError, events::CounterDecremented, state::Counter},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Decrement {
    #[account(mut, address = counter_account.authority @ CounterError::Unauthorized)]
    pub authority: Signer,

    #[account(mut, seeds = [b"counter", authority.address().as_ref()], bump)]
    pub counter_account: Account<Counter>,
}

pub fn decrement(ctx: &mut Context<Decrement>) -> Result<()> {
    let counter = &mut ctx.accounts.counter_account;

    let count = counter
        .count
        .checked_sub(1u64)
        .ok_or(CounterError::Underflow)?;
    counter.count = count;

    emit!(CounterDecremented {
        new_count: count.get(),
        timestamp: Clock::get()?.unix_timestamp,
    });

    Ok(())
}
