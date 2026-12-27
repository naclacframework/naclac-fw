//! `emergency_refund`: returns a bet's stake from a cancelled pool, or from a
//! pool left unresolved past its refund timeout, and closes the bet; the last
//! refund also empties and closes the pool.

use {
    crate::{
        constants::{REFUND_TIMEOUT_SECONDS, SEED_POOL_VAULT},
        errors::CustomError,
        events::BetRefunded,
        groups::BetPayoutAccounts,
        state::{Bet, BetStatus, Pool, PoolStatus, Protocol, Stake},
        utils::vault::{close_pool_account, empty_vault, pay_from_vault},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct EmergencyRefund {
    #[account(group)]
    pub payout: BetPayoutAccounts,
}

/// Refunds deposited stake after cancellation or an unresolved-pool timeout.
pub fn emergency_refund(ctx: Context<EmergencyRefund>) -> Result {
    let accounts = &mut ctx.accounts.payout;

    let pool_status = accounts
        .pool
        .status
        .get()
        .map_err(|_| CustomError::InvalidPoolStatus)?;
    require!(
        matches!(
            pool_status,
            PoolStatus::Upcoming | PoolStatus::Active | PoolStatus::Closed | PoolStatus::Cancelled
        ),
        CustomError::AlreadyResolved
    );

    let bet_status = accounts
        .bet
        .status
        .get()
        .map_err(|_| CustomError::InvalidBet)?;
    require!(
        matches!(
            bet_status,
            BetStatus::Pending | BetStatus::Delegated | BetStatus::Active
        ),
        CustomError::AlreadyClaimed
    );

    if pool_status != PoolStatus::Cancelled {
        let refund_opens_at = accounts
            .bet
            .end_timestamp
            .checked_add(REFUND_TIMEOUT_SECONDS)
            .ok_or(CustomError::MathOverflow)?;
        require!(
            Clock::get()?.unix_timestamp > refund_opens_at,
            CustomError::TimeoutNotMet
        );
    }

    let amount = accounts.stake.amount;

    pay_from_vault(
        &accounts.token_program,
        &accounts.pool,
        &mut accounts.pool_vault,
        &accounts.token_mint,
        &mut accounts.user_token_account,
        amount,
    )?;

    let pool = &mut accounts.pool;
    pool.total_staked = pool
        .total_staked
        .checked_sub(amount)
        .ok_or(CustomError::MathOverflow)?;
    pool.total_participants = pool
        .total_participants
        .checked_sub(1)
        .ok_or(CustomError::MathOverflow)?;
    pool.remaining_participants = pool
        .remaining_participants
        .checked_sub(1)
        .ok_or(CustomError::MathOverflow)?;

    accounts.bet.status.set(BetStatus::Claimed);

    emit!(BetRefunded {
        bet_address: accounts.bet.address(),
        user: accounts.user.address(),
        amount,
        is_emergency: Bool::TRUE,
    });

    if accounts.pool.remaining_participants == 0 {
        empty_vault(
            &accounts.token_program,
            &accounts.pool,
            &mut accounts.pool_vault,
            &accounts.token_mint,
            &mut accounts.treasury_token_account,
            &mut accounts.sponsor,
        )?;
        close_pool_account(&mut accounts.pool,&accounts.sponsor)?;
    }

    Ok(())
}
