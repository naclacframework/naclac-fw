use {
    crate::{
        errors::TreasuryError,
        state::{Status, Treasury},
    },
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct SetStatus {
    pub admin: Signer,

    #[account(mut, has_one(admin))]
    pub treasury: Account<Treasury>,
}

pub fn set_status(accounts: &mut SetStatus, status: Status) -> Result<(), ProgramError> {
    let treasury = &mut accounts.treasury;
    require!(
        Status::from_zc(&treasury.status) != status,
        TreasuryError::SameStatus
    );
    treasury.status = status.to_zc();
    Ok(())
}
