//! Adds a member to a treasury; only its admin may.

use {
    crate::{errors::TreasuryError, groups::AdminTreasuryAccounts, state::Treasury},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct AddMember {
    #[account(group)]
    pub managed: AdminTreasuryAccounts,
}

pub fn add_member(ctx: Context<AddMember>, member: Address) -> Result {
    let members = &mut ctx.accounts.managed.treasury.members;
    require!(!members.contains(&member), TreasuryError::AlreadyMember);
    require!(!members.is_full(), TreasuryError::MembersFull);
    members.try_push(member)?;
    Ok(())
}
