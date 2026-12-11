//! `delegate_bet`: hands a user's bet account to the delegation program so
//! predictions can be placed and updated privately in the rollup.

use {
    crate::{
        constants::DELEGATION_PROGRAM_ID,
        state::{Bet, Pool},
    },
    ephemeral_rollups_pinocchio::{instruction::delegate_account, types::DelegateConfig},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct DelegateBet {
    pub user: Signer,

    #[account(mut)]
    pub payer: Signer,

    #[account(
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
    )]
    pub pool: Account<Pool>,

    /// SAFETY: moved to the delegation program by the delegation CPI, never
    /// deserialized here; `owner` and `seeds` pin it to this user's bet in
    /// this pool.
    #[account(
        mut,
        owner = crate::ID,
        seeds = Bet::seeds(pool.address(), user.address()),
        bump,
    )]
    pub bet: UncheckedAccount,

    /// SAFETY: only its address is read, as the validator the delegation binds to.
    pub validator: UncheckedAccount,

    /// SAFETY: created by the delegation CPI under this program's buffer seeds
    /// for the bet; the runtime rejects any other address.
    #[account(mut)]
    pub buffer: UncheckedAccount,

    /// SAFETY: written and validated by the delegation program.
    #[account(mut)]
    pub delegation_record: UncheckedAccount,

    /// SAFETY: written and validated by the delegation program.
    #[account(mut)]
    pub delegation_metadata: UncheckedAccount,

    /// SAFETY: only its address is read, as the delegated account's owner.
    #[account(address = crate::ID)]
    pub owner_program: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = DELEGATION_PROGRAM_ID)]
    pub delegation_program: UncheckedAccount,

    pub system_program: Program<System>,
}

/// Delegates the signer's bet in this pool to `validator`; `payer` funds the
/// delegation's transient accounts.
pub fn delegate_bet(ctx: Context<DelegateBet>) -> Result {
    let accounts = &*ctx.accounts;
    let pool = accounts.pool.address();
    let user = accounts.user.address();
    let seeds = Bet::seeds(&pool, &user);

    let mut views = [
        accounts.payer.to_unchecked_account().view,
        accounts.bet.view,
        accounts.owner_program.view,
        accounts.buffer.view,
        accounts.delegation_record.view,
        accounts.delegation_metadata.view,
        accounts.system_program.to_unchecked_account().view,
    ];

    delegate_account(
        &mut views,
        &seeds.as_slices(),
        ctx.bumps.bet,
        DelegateConfig {
            validator: Some(*accounts.validator.view.address()),
            ..DelegateConfig::default()
        },
    )
}
