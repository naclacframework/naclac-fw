//! `set_pause`: turns the protocol-wide pause on or off.

use {
    crate::{errors::CustomError, state::Protocol},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct SetPause {
    #[account(
        mut,
        seeds = Protocol::seeds(),
        bump,
        admin = admin @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,

    pub admin: Signer,
}

/// Sets the protocol-wide pause flag under the current admin's authority.
pub fn set_pause(ctx: Context<SetPause>, paused: Bool) -> Result {
    ctx.accounts.protocol.paused = paused;

    Ok(())
}
