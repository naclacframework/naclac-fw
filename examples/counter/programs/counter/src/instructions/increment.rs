use {
    crate::{
        errors::CounterError,
        events::CounterIncremented,
        state::counter::Counter,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Increment {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        seeds = Counter::seeds(),
        authority = authority @ CounterError::Unauthorized
    )]
    pub counter_account: Account<Counter>,
}

pub fn increment(ctx: Context<Increment>) -> Result {
    let counter_account = &mut ctx.accounts.counter_account;

    let new_count = counter_account
        .count
        .checked_add(1)
        .ok_or(NaclacError::ArithmeticOverflow)?;
    counter_account.count = new_count;

    emit!(CounterIncremented {
        new_count,
        timestamp: unix_timestamp()?,
    });

    Ok(())
}
