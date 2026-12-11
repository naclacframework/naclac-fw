//! `initialize_protocol`: creates the protocol singleton with its admin, treasury and fee.

use {
    crate::{
        constants::MAX_FEE_BPS, errors::CustomError, events::ProtocolInitialized,
        state::Protocol,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitializeProtocol {
    #[account(
        init,
        payer = admin,
        seeds = Protocol::seeds(),
    )]
    pub protocol: Account<Protocol>,

    #[account(mut)]
    pub admin: Signer,

    /// SAFETY: Only this wallet's address is persisted; no data or authority is trusted, including when it repeats another account.
    #[account(dup)]
    pub treasury_wallet: UncheckedAccount,

    pub system_program: Program<System>,
}

/// Establishes an unpaused protocol owned by the signing admin.
pub fn initialize_protocol(ctx: Context<InitializeProtocol>, protocol_fee_bps: u64) -> Result {
    require!(protocol_fee_bps <= MAX_FEE_BPS, CustomError::InvalidFee);

    let treasury_wallet = ctx.accounts.treasury_wallet.address();
    require!(
        treasury_wallet != Address::default(),
        CustomError::InvalidTreasury
    );

    let admin = ctx.accounts.admin.address();

    let protocol = &mut ctx.accounts.protocol;
    protocol.admin = admin;
    protocol.treasury_wallet = treasury_wallet;
    protocol.protocol_fee_bps = protocol_fee_bps;
    protocol.paused = Bool::FALSE;
    protocol.batch_settle_wait_duration = 60;
    protocol.total_pools = 0;

    emit!(ProtocolInitialized {
        admin,
        fee_wallet: treasury_wallet,
    });

    Ok(())
}
