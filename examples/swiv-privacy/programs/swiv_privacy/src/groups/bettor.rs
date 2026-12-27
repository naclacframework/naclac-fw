//! The accounts a user needs to write a prediction into their bet.

use {
    crate::{state::{Bet, Pool, Protocol}},
    naclac_lang::prelude::*,
};

/// A user's own bet in a pool, which the user signs for.
#[derive(Accounts)]
pub struct BettorAccounts {
    pub user: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
    )]
    pub pool: Account<Pool>,

    #[account(
        mut,
        seeds = Bet::seeds(pool.address(), user.address()),
        bump = bet.bump,
    )]
    pub bet: Account<Bet>,
}
