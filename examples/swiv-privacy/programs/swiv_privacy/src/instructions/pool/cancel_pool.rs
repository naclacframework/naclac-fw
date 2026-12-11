//! `cancel_pool`: cancels a pool before resolution so stakes can be refunded.

use {
    crate::{
        errors::CustomError,
        state::{Pool, PoolStatus, Protocol},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CancelPool {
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

/// Cancels a pool before resolution so participants can reclaim their stakes.
pub fn cancel_pool(ctx: Context<CancelPool>) -> Result {
    let pool = &mut ctx.accounts.pool;

    let status = pool
        .status
        .get()
        .map_err(|_| CustomError::InvalidPoolStatus)?;
    require!(
        matches!(
            status,
            PoolStatus::Upcoming | PoolStatus::Active | PoolStatus::Closed
        ),
        CustomError::PoolNotCancellable
    );

    pool.status.set(PoolStatus::Cancelled);

    Ok(())
}
