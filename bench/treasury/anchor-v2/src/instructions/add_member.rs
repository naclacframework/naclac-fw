use {
    crate::{errors::TreasuryError, state::Treasury},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct AddMember {
    #[account(address = treasury.admin)]
    pub admin: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,
}

pub fn add_member(ctx: &mut Context<AddMember>, member: Address) -> Result<()> {
    let members = &mut ctx.accounts.treasury.members;
    require!(!members.contains(&member), TreasuryError::AlreadyMember);
    require!(!members.is_full(), TreasuryError::MembersFull);
    members.try_push(member)?;
    Ok(())
}
