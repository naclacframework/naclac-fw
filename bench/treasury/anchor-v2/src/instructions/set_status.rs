use {
    crate::{
        errors::TreasuryError,
        state::{Status, Treasury},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct SetStatus {
    #[account(address = treasury.admin)]
    pub admin: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,
}

pub fn set_status(ctx: &mut Context<SetStatus>, status: u8) -> Result<()> {
    let status = Status::from_arg(status)?;
    let treasury = &mut ctx.accounts.treasury;
    require!(
        Status::from_stored(treasury.status)? != status,
        TreasuryError::SameStatus
    );
    treasury.status = status as u8;
    Ok(())
}
