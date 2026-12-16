use {
    crate::{errors::TreasuryError, state::Treasury},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct RemoveMember {
    pub admin: Signer,

    #[account(mut, has_one(admin))]
    pub treasury: Account<Treasury>,
}

pub fn remove_member(accounts: &mut RemoveMember, member: Address) -> Result<(), ProgramError> {
    let treasury = &mut accounts.treasury;
    let Some(index) = treasury
        .members
        .iter()
        .position(|existing| *existing == member)
    else {
        return Err(TreasuryError::NotAMember.into());
    };
    require!(
        treasury.members.len() > usize::from(treasury.threshold),
        TreasuryError::BelowThreshold
    );
    let _ = treasury.members.remove(index);
    Ok(())
}
