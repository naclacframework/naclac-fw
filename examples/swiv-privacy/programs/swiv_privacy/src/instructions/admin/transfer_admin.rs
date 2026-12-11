//! `transfer_admin`: hands protocol authority to a new address.

use {
    crate::{errors::CustomError, state::Protocol},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct TransferAdmin {
    #[account(mut)]
    pub current_admin: Signer,

    #[account(
        mut,
        seeds = Protocol::seeds(),
        bump,
        admin = current_admin @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,
}

/// Transfers protocol authority to a nonzero address authorized by the current admin.
pub fn transfer_admin(ctx: Context<TransferAdmin>, new_admin: Address) -> Result {
    require!(new_admin != Address::default(), CustomError::InvalidAdmin);

    ctx.accounts.protocol.admin = new_admin;

    Ok(())
}
