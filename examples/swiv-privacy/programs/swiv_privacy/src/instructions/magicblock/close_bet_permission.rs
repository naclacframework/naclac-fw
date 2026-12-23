//! `close_bet_permission`: removes a delegated bet's private-access permission
//! in the rollup once its pool has ended, so the bet can be undelegated.

use {
    crate::{
        constants::{MAGIC_ACCOUNT_VAULT_ID, PERMISSION_PROGRAM_ID},
        errors::CustomError,
        state::{Bet, Pool},
    },
    ephemeral_rollups_pinocchio::acl::CloseEphemeralPermission,
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CloseBetPermission {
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

    /// SAFETY: only forwarded to the permission program; never read here.
    #[account(mut)]
    pub permission: UncheckedAccount,

    /// SAFETY: only invoked, never read.
    #[account(address = PERMISSION_PROGRAM_ID)]
    pub permission_program: UncheckedAccount,

    /// SAFETY: only forwarded to the permission program; never read here.
    #[account(mut, address = MAGIC_ACCOUNT_VAULT_ID)]
    pub vault: UncheckedAccount,

    /// SAFETY: only forwarded to the permission program; never read here.
    pub magic_program: UncheckedAccount,
}

/// Closes the bet's permission, signed by the bet PDA, once the pool's end time
/// has passed.
pub fn close_bet_permission(ctx: Context<CloseBetPermission>) -> Result {
    let accounts = &mut *ctx.accounts;

    require!(
        Clock::get()?.unix_timestamp >= accounts.pool.end_time,
        CustomError::UndelegationTooEarly
    );

    let (pool, user) = (accounts.bet.pool_pubkey, accounts.bet.user_pubkey);
    let bump = [accounts.bet.bump];
    let seeds = Bet::seeds(&pool, &user);
    let signer_seeds = seeds.signer_seeds(&bump);
    let signers = [signer_seeds.signer()];

    accounts.bet.with_borrow_released(|bet| {
        CloseEphemeralPermission {
            permissioned_account: &bet.view,
            permission: &accounts.permission.view,
            payer: &bet.view,
            authority: &bet.view,
            vault: &accounts.vault.view,
            magic_program: &accounts.magic_program.view,
            permission_program: &accounts.permission_program.view,
            authority_is_signer: false,
        }
        .invoke_signed(CpiSigner::as_pinocchio(&signers))
    })
}
