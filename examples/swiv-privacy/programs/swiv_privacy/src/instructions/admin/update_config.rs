//! `update_config`: changes the treasury, fee or settlement wait under the admin's authority.

use {
    crate::{
        constants::MAX_FEE_BPS, errors::CustomError, events::ConfigUpdated, state::Protocol,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct UpdateConfig {
    #[account(mut)]
    pub admin: Signer,

    #[account(
        mut,
        seeds = Protocol::seeds(),
        bump,
        admin = admin @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,

    pub system_program: Program<System>,
}

/// Applies only the supplied policy values, after validating all of them.
pub fn update_config(
    ctx: Context<UpdateConfig>,
    new_treasury: Option<Address>,
    new_protocol_fee_bps: Option<u64>,
    new_batch_settle_wait_duration: Option<i64>,
) -> Result {
    if let Some(treasury) = new_treasury {
        require!(treasury != Address::default(), CustomError::InvalidTreasury);
    }
    if let Some(fee) = new_protocol_fee_bps {
        require!(fee <= MAX_FEE_BPS, CustomError::InvalidFee);
    }
    if let Some(duration) = new_batch_settle_wait_duration {
        require!(duration >= 0, CustomError::InvalidTime);
    }

    let protocol = &mut ctx.accounts.protocol;

    if let Some(treasury) = new_treasury {
        protocol.treasury_wallet = treasury;
    }
    if let Some(fee) = new_protocol_fee_bps {
        protocol.protocol_fee_bps = fee;
    }
    if let Some(duration) = new_batch_settle_wait_duration {
        protocol.batch_settle_wait_duration = duration;
    }

    emit!(ConfigUpdated {
        treasury: Opt::from(new_treasury),
        protocol_fee_bps: Opt::from(new_protocol_fee_bps),
        batch_settle_wait_duration: Opt::from(new_batch_settle_wait_duration),
    });

    Ok(())
}
