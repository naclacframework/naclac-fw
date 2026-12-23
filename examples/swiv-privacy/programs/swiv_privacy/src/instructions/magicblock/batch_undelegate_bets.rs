//! `batch_undelegate_bets`: commits the delegated bets passed as remaining
//! accounts to L1 and returns them to this program once they are scored and
//! their pool has ended, or at any time when the protocol admin asks.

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
pub struct BatchUndelegateBets {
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

    /// SAFETY: written by the magic program during the commit.
    #[account(mut, address = MAGIC_CONTEXT_ID)]
    pub magic_context: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = MAGIC_PROGRAM_ID)]
    pub magic_program: UncheckedAccount,

    /// The delegated bets to commit and undelegate.
    #[account(mut, pool_pubkey = pool @ CustomError::PoolMismatch)]
    pub bets: Remaining<Account<Bet>>,
}

/// Schedules the commit and undelegation of every bet in `bets`. Each must be
/// a writable bet PDA of this pool, and one commit is scheduled per bet.
/// Anyone may undelegate a scored bet once the pool has ended; the protocol
/// admin may undelegate any bet at any time.
pub fn batch_undelegate_bets(ctx: Context<BatchUndelegateBets>) -> Result {
    let accounts = &*ctx.accounts;
    let pool_key = accounts.pool.address();

    require!(!accounts.bets.is_empty(), CustomError::InvalidBet);

    let is_admin = accounts.payer.address() == accounts.protocol.admin;
    let ended = Clock::get()?.unix_timestamp >= accounts.pool.end_time;

    let payer = accounts.payer.to_unchecked_account().view;

    for bet in accounts.bets.iter() {
        let mut bet = bet?;

        let user = bet.user_pubkey;
        let seeds = Bet::seeds(&pool_key, &user);
        let expected = derive_program_address(&seeds.as_slices(), bet.bump, ctx.program_id);
        require!(expected == bet.address(), CustomError::SeedMismatch);

        let status = bet.status.get().map_err(|_| CustomError::InvalidBet)?;
        require!(
            is_admin || (status == BetStatus::Resolved && ended),
            CustomError::UndelegationNotAllowed
        );

        bet.with_borrow_released(|bet| {
            commit_and_undelegate_accounts(
                &payer,
                &[bet.view],
                &accounts.magic_context.view,
                &accounts.magic_program.view,
                None,
                None,
            )
        })?;
    }

    Ok(())
}
