use {
    crate::{
        errors::CounterError,
        events::CounterDecremented,
        state::counter::Counter,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Decrement {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        seeds = Counter::seeds(),
        authority = authority @ CounterError::Unauthorized
    )]
    pub counter_account: Account<Counter>,
}

pub fn decrement(ctx: Context<Decrement>) -> Result {
    let counter_account = &mut ctx.accounts.counter_account;

    require!(counter_account.count > 0, CounterError::Underflow);
    let new_count = counter_account.count - 1;
    counter_account.count = new_count;

    emit!(CounterDecremented {
        new_count,
        timestamp: unix_timestamp()?,
    });

    Ok(())
}
