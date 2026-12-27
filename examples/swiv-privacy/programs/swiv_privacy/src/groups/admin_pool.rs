//! The accounts the protocol admin needs to change a pool's status.

use {
    crate::{errors::CustomError, state::{Pool, Protocol}},
    naclac_lang::prelude::*,
};

/// A pool, writable only with the protocol admin's signature.
#[derive(Accounts)]
pub struct AdminPoolAccounts {
    pub admin: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
        admin = admin @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        mut,
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
    )]
    pub pool: Account<Pool>,
}
