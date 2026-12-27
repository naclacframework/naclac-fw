//! `update_bet`: changes a user's prediction. It moves no tokens and records no
//! stake; stake lives only in the L1 `Stake` account.

use {
    crate::{
        errors::CustomError,
        groups::BettorAccounts,
        state::{Bet, BetStatus, Pool, Protocol},
        utils::pool::require_open,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct UpdateBet {
    #[account(group)]
    pub betting: BettorAccounts,
}

/// Replaces the prediction and counts the change toward the conviction bonus.
pub fn update_bet(ctx: Context<UpdateBet>, new_prediction: u64) -> Result {
    let accounts = &mut ctx.accounts.betting;

    require!(!accounts.protocol.paused.get(), CustomError::Paused);
    require_open(&accounts.pool, Clock::get()?.unix_timestamp)?;

    let bet = &mut accounts.bet;
    let status = bet.status.get().map_err(|_| CustomError::InvalidBet)?;
    require!(status != BetStatus::Delegated, CustomError::BetNotPlaced);
    require!(status == BetStatus::Active, CustomError::InvalidBet);

    bet.prediction = new_prediction;
    bet.update_count = bet
        .update_count
        .checked_add(1)
        .ok_or(CustomError::MathOverflow)?;

    Ok(())
}
