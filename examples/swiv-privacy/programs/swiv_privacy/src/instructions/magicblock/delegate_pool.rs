//! `delegate_pool`: hands a pool account to the delegation program so it can be
//! resolved and scored in the private rollup.

use {
    crate::{
        constants::DELEGATION_PROGRAM_ID,
        errors::CustomError,
        groups::DelegationAccounts,
        state::{Pool, Protocol},
    },
    ephemeral_rollups_pinocchio::{instruction::delegate_account, types::DelegateConfig},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(pool_id: u64)]
pub struct DelegatePool {
    #[account(mut)]
    pub admin: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
        admin = admin @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,

    /// SAFETY: moved to the delegation program by the delegation CPI, never
    /// deserialized here; `owner` and `seeds` pin it to this admin's pool.
    #[account(
        mut,
        owner = crate::ID,
        seeds = Pool::seeds(admin.address(), pool_id),
        bump,
    )]
    pub pool: UncheckedAccount,

    /// SAFETY: only its address is read, as the validator the delegation binds to.
    pub validator: UncheckedAccount,

    #[account(group)]
    pub delegation: DelegationAccounts,
}

/// Delegates the pool PDA of `pool_id`, created by the admin, to `validator`,
/// which must be the validator recorded in the pool.
pub fn delegate_pool(ctx: Context<DelegatePool>, pool_id: u64) -> Result {
    let accounts = &*ctx.accounts;

    {
        let pool = Account::<Pool>::try_from(&accounts.pool, 2)?;
        require!(
            pool.validator == accounts.validator.address(),
            CustomError::InvalidValidator
        );
    }

    let admin = accounts.admin.address();
    let seeds = Pool::seeds(&admin, &pool_id);

    let mut views = [
        accounts.admin.to_unchecked_account().view,
        accounts.pool.view,
        accounts.delegation.owner_program.view,
        accounts.delegation.buffer.view,
        accounts.delegation.delegation_record.view,
        accounts.delegation.delegation_metadata.view,
        accounts.delegation.system_program.to_unchecked_account().view,
    ];

    delegate_account(
        &mut views,
        &seeds.as_slices(),
        ctx.bumps.pool,
        DelegateConfig {
            validator: Some(*accounts.validator.view.address()),
            ..DelegateConfig::default()
        },
    )
}
