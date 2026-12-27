//! Pauses or resumes a treasury; only its admin may.

use {
    crate::{errors::TreasuryError, groups::AdminTreasuryAccounts, state::Treasury, types::Status},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct SetStatus {
    #[account(group)]
    pub managed: AdminTreasuryAccounts,
}

pub fn set_status(ctx: Context<SetStatus>, status: Status) -> Result {
    let treasury = &mut ctx.accounts.managed.treasury;
    require!(treasury.status.get()? != status, TreasuryError::SameStatus);
    treasury.status.set(status);
    Ok(())
}
