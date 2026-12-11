//! `batch_undelegate_bets`: commits the delegated bets passed as remaining
//! accounts to L1 and returns them to this program once their pool has ended.

use {
    crate::{
        constants::{MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID},
        errors::CustomError,
        state::{Bet, Pool},
    },
    ephemeral_rollups_pinocchio::instruction::commit_and_undelegate_accounts,
    naclac_lang::prelude::*,
};

const MAX_BETS_PER_BATCH: usize = 14;

#[derive(Accounts)]
pub struct BatchUndelegateBets {
    #[account(mut)]
    pub payer: Signer,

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
}

/// Schedules the commit and undelegation of up to `MAX_BETS_PER_BATCH` bets of
/// this pool once its end time has passed. Every remaining account must be a
/// writable bet PDA of this pool.
pub fn batch_undelegate_bets(ctx: Context<BatchUndelegateBets>) -> Result {
    let accounts = &*ctx.accounts;
    let pool_key = accounts.pool.address();

    require!(
        Clock::get()?.unix_timestamp >= accounts.pool.end_time,
        CustomError::UndelegationTooEarly
    );

    let count = ctx.remaining_accounts.len();
    require!(
        (1..=MAX_BETS_PER_BATCH).contains(&count),
        CustomError::InvalidBet
    );

    let payer = accounts.payer.to_unchecked_account().view;
    let mut views = [payer; MAX_BETS_PER_BATCH];

    for (index, info) in ctx.remaining_accounts.iter().enumerate() {
        require!(
            info.owner() == *ctx.program_id && info.is_writable(),
            CustomError::InvalidBet
        );

        let bet = Account::<Bet>::try_from(info, index + 2)?;
        require!(bet.pool_pubkey == pool_key, CustomError::PoolMismatch);

        let user = bet.user_pubkey;
        let seeds = Bet::seeds(&pool_key, &user);
        let expected = derive_program_address(&seeds.as_slices(), bet.bump, ctx.program_id);
        require!(expected == info.address(), CustomError::SeedMismatch);

        views[index] = info.view;
    }

    commit_and_undelegate_accounts(
        &payer,
        &views[..count],
        &accounts.magic_context.view,
        &accounts.magic_program.view,
        None,
        None,
    )
}
