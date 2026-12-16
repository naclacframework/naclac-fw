use {
    crate::{errors::CounterError, events::CounterDecremented, state::Counter},
    quasar_lang::{
        prelude::*,
        sysvars::{clock::Clock, Sysvar as _},
    },
};

#[derive(Accounts)]
pub struct Decrement {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, has_one(authority) @ CounterError::Unauthorized, address = Counter::seeds(authority.address()))]
    pub counter_account: Account<Counter>,
}

pub fn decrement(accounts: &mut Decrement) -> Result<(), ProgramError> {
    let counter = &mut accounts.counter_account;

    let count = counter
        .count
        .checked_sub(1u64)
        .ok_or(CounterError::Underflow)?;
    counter.count = count;

    emit!(CounterDecremented {
        new_count: count.get(),
        timestamp: Clock::get()?.unix_timestamp.get(),
    });

    Ok(())
}
