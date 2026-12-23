//! `undelegate_bet`: commits one delegated bet's final state to L1 and returns
//! it to this program once it is scored and its pool has ended, or at any time
//! when the protocol admin asks.

use {
    crate::{
        constants::{MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID},
        errors::CustomError,
        state::{Bet, BetStatus, Pool, Protocol},
    },
    ephemeral_rollups_pinocchio::instruction::commit_and_undelegate_accounts,
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct UndelegateBet {
    #[account(mut)]
    pub payer: Signer,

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
        seeds = Bet::seeds(bet.pool_pubkey, bet.user_pubkey),
        bump = bet.bump,
        pool_pubkey = pool @ CustomError::PoolMismatch,
    )]
    pub bet: Account<Bet>,

    /// SAFETY: written by the magic program during the commit.
    #[account(mut, address = MAGIC_CONTEXT_ID)]
    pub magic_context: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = MAGIC_PROGRAM_ID)]
    pub magic_program: UncheckedAccount,
}

/// Schedules the bet's commit and undelegation. Anyone may do so once the bet
/// is scored and the pool has ended; the protocol admin may do so at any time.
pub fn undelegate_bet(ctx: Context<UndelegateBet>) -> Result {
    let accounts = &mut *ctx.accounts;

    let status = accounts
        .bet
        .status
        .get()
        .map_err(|_| CustomError::InvalidBet)?;
    let is_admin = accounts.payer.address() == accounts.protocol.admin;
    require!(
        is_admin
            || (status == BetStatus::Resolved
                && Clock::get()?.unix_timestamp >= accounts.pool.end_time),
        CustomError::UndelegationNotAllowed
    );

    accounts.bet.with_borrow_released(|bet| {
        commit_and_undelegate_accounts(
            &accounts.payer.to_unchecked_account().view,
            &[bet.view],
            &accounts.magic_context.view,
            &accounts.magic_program.view,
            None,
            None,
        )
    })
}
