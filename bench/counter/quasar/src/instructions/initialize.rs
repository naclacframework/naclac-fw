use {
    crate::state::{Counter, CounterInner},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Initialize {
    #[account(mut)]
    pub payer: Signer,

    #[account(mut, init, payer = payer, address = Counter::seeds(payer.address()))]
    pub counter_account: Account<Counter>,

    pub system_program: Program<SystemProgram>,
}

pub fn initialize(accounts: &mut Initialize) -> Result<(), ProgramError> {
    accounts.counter_account.set_inner(CounterInner {
        count: 0,
        authority: *accounts.payer.address(),
    });

    Ok(())
}
