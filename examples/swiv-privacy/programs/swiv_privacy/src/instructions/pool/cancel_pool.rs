//! `cancel_pool`: cancels a pool before resolution so stakes can be refunded.

use {
    crate::{
        errors::CustomError,
        groups::AdminPoolAccounts,
        state::{Pool, PoolStatus, Protocol},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CancelPool {
    #[account(group)]
    pub managed: AdminPoolAccounts,
}

/// Cancels a pool before resolution so participants can reclaim their stakes.
pub fn cancel_pool(ctx: Context<CancelPool>) -> Result {
    let pool = &mut ctx.accounts.managed.pool;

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
