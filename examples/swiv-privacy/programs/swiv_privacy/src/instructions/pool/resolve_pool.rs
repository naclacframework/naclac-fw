//! `resolve_pool`: records a pool's final outcome and starts scoring.

use {
    crate::{
        errors::CustomError,
        groups::AdminPoolAccounts,
        state::{Pool, PoolStatus, Protocol},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct ResolvePool {
    #[account(group)]
    pub managed: AdminPoolAccounts,
}

/// Begins a single resolution after the pool's end time. An outcome of zero
/// scores every bet zero, so each participant is refunded their stake.
pub fn resolve_pool(ctx: Context<ResolvePool>, final_outcome: u64) -> Result {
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
        CustomError::AlreadyResolved
    );

    let now = Clock::get()?.unix_timestamp;
    require!(now >= pool.end_time, CustomError::DurationTooShort);

    pool.resolution_result = final_outcome;
    pool.resolution_ts = now;
    pool.remaining_participants = pool.total_participants;
    pool.status.set(PoolStatus::Resolving);

    Ok(())
}
