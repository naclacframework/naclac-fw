//! Pool lifecycle guards and stake/payout accounting shared by the instructions.

use {
    crate::{
        errors::CustomError,
        state::{Pool, PoolStatus, Stake},
    },
    naclac_lang::prelude::*,
};

/// Rejects entries outside the pool's live betting interval or lifecycle.
pub fn require_open(pool: &Pool, now: i64) -> Result {
    let status = pool
        .status
        .get()
        .map_err(|_| CustomError::InvalidPoolStatus)?;

    require!(
        matches!(status, PoolStatus::Upcoming | PoolStatus::Active),
        CustomError::MarketClosed
    );
    require!(now >= pool.start_time, CustomError::DurationTooShort);
    require!(now < pool.cutoff_time, CustomError::MarketClosed);

    Ok(())
}

/// Adds an already-deposited `amount` to the user's stake and the pool's running total.
pub fn record_stake(pool: &mut Pool, stake: &mut Stake, amount: u64) -> Result {
    stake.amount = stake
        .amount
        .checked_add(amount)
        .ok_or(CustomError::MathOverflow)?;

    pool.total_staked = pool
        .total_staked
        .checked_add(amount)
        .ok_or(CustomError::MathOverflow)?;

    Ok(())
}

/// Computes only this bet's entitlement; unallocated dust is never a user payout.
pub fn payout_amount(total_weight: u128, pot: u64, weight: u128, stake: u64) -> Result<u64> {
    if total_weight == 0 {
        return Ok(stake);
    }

    let amount = weight
        .checked_mul(u128::from(pot))
        .ok_or(CustomError::MathOverflow)?
        .checked_div(total_weight)
        .ok_or(CustomError::MathOverflow)?;

    u64::try_from(amount).map_err(|_| CustomError::MathOverflow.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_order_does_not_change_entitlements() {
        assert_eq!(payout_amount(3, 101, 2, 50).unwrap(), 67);
        assert_eq!(payout_amount(3, 101, 1, 50).unwrap(), 33);
        assert_eq!(payout_amount(3, 101, 0, 50).unwrap(), 0);
    }

    #[test]
    fn no_winners_refunds_only_deposited_stake() {
        assert_eq!(payout_amount(0, 999, 0, 50).unwrap(), 50);
    }

    #[test]
    fn payout_overflow_is_an_error() {
        assert!(payout_amount(u128::MAX, u64::MAX, u128::MAX, 1).is_err());
        assert!(payout_amount(1, u64::MAX, 2, 1).is_err());
    }
}
