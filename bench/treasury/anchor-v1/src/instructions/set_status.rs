use {
    crate::{
        errors::TreasuryError,
        state::{Status, Treasury},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct SetStatus<'info> {
    pub admin: Signer<'info>,

    #[account(mut, has_one = admin)]
    pub treasury: Account<'info, Treasury>,
}

pub fn set_status(ctx: Context<SetStatus>, status: Status) -> Result<()> {
    let treasury = &mut ctx.accounts.treasury;
    require!(treasury.status != status, TreasuryError::SameStatus);
    treasury.status = status;
    Ok(())
}
