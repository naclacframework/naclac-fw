use {
    crate::{
        errors::TreasuryError,
        state::{Treasury, MAX_MEMBERS},
    },
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct AddMember {
    pub admin: Signer,

    #[account(mut, has_one(admin))]
    pub treasury: Account<Treasury>,
}

pub fn add_member(accounts: &mut AddMember, member: Address) -> Result<(), ProgramError> {
    let members = &mut accounts.treasury.members;
    require!(!members.contains(&member), TreasuryError::AlreadyMember);
    require!(members.len() < MAX_MEMBERS, TreasuryError::MembersFull);
    members.try_push(member)?;
    Ok(())
}
