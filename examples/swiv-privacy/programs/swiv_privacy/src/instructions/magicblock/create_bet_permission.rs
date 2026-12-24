//! `create_bet_permission`: makes a delegated bet private to its user in the
//! rollup by creating an ephemeral permission with the user as sole member.

use {
    crate::{
        constants::{MAGIC_ACCOUNT_VAULT_ID, PERMISSION_PROGRAM_ID, SEED_BET},
        errors::CustomError,
        state::Bet,
    },
    ephemeral_rollups_pinocchio::acl::{
        CreateEphemeralPermission, EphemeralMembersArgs, Member, MemberFlags, MAX_MEMBER_SIZE,
    },
    naclac_lang::prelude::*,
};

const PERMISSION_INSTRUCTION_LEN: usize = 8 + 1 + MAX_MEMBER_SIZE;

#[derive(Accounts)]
pub struct CreateBetPermission {
    /// SAFETY: only its address is read, as the permission's sole member; the
    /// bet's seeds tie it to the bet.
    pub user: UncheckedAccount,

    /// SAFETY: only its address is read, to derive the bet's seeds.
    pub pool: UncheckedAccount,

    /// SAFETY: signs the permission CPI as the permissioned account and payer;
    /// `seeds` pins it to the bet of `user` in `pool`.
    #[account(
        mut,
        owner = crate::ID @ CustomError::InvalidBet,
        seeds = Bet::seeds(pool.address(), user.address()),
        bump,
    )]
    pub bet: UncheckedAccount,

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

/// Creates a private permission for the bet, paid for and signed by the bet PDA.
pub fn create_bet_permission(ctx: Context<CreateBetPermission>) -> Result {
    let accounts = &*ctx.accounts;
    let pool = accounts.pool.address();
    let user = accounts.user.address();
    let bump = [ctx.bumps.bet];

    let seeds = SignerSeeds::new([SEED_BET, pool.as_ref(), user.as_ref(), &bump]);
    let signers = [seeds.signer()];

    let member = Member {
        flags: MemberFlags::from_acl_flag_byte(MemberFlags::AUTHORITY),
        pubkey: *accounts.user.view.address(),
    };

    CreateEphemeralPermission {
        permissioned_account: &accounts.bet.view,
        permission: &accounts.permission.view,
        payer: &accounts.bet.view,
        vault: &accounts.vault.view,
        magic_program: &accounts.magic_program.view,
        permission_program: &accounts.permission_program.view,
        args: EphemeralMembersArgs {
            is_private: true,
            members: core::slice::from_ref(&member),
        },
    }
    .invoke_signed::<PERMISSION_INSTRUCTION_LEN>(CpiSigner::as_pinocchio(&signers))
}
