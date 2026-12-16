use {
    crate::{errors::CounterError, events::CounterIncremented, state::Counter},
    quasar_lang::{
        prelude::*,
        sysvars::{clock::Clock, Sysvar as _},
    },
};

#[derive(Accounts)]
pub struct Increment {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, has_one(authority) @ CounterError::Unauthorized, address = Counter::seeds(authority.address()))]
    pub counter_account: Account<Counter>,
}

pub fn increment(accounts: &mut Increment) -> Result<(), ProgramError> {
    let counter = &mut accounts.counter_account;

    let count = counter
        .count
        .checked_add(1u64)
        .ok_or(CounterError::Overflow)?;
    counter.count = count;

    emit!(CounterIncremented {
        new_count: count.get(),
        timestamp: Clock::get()?.unix_timestamp.get(),
    });

    Ok(())
}
