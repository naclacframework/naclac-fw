use {
    crate::{
        errors::TreasuryError,
        state::{Treasury, MAX_MEMBERS},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct AddMember<'info> {
    pub admin: Signer<'info>,

    #[account(mut, has_one = admin)]
    pub treasury: Account<'info, Treasury>,
}

pub fn add_member(ctx: Context<AddMember>, member: Pubkey) -> Result<()> {
    let members = &mut ctx.accounts.treasury.members;
    require!(!members.contains(&member), TreasuryError::AlreadyMember);
    require!(members.len() < MAX_MEMBERS, TreasuryError::MembersFull);
    members.push(member);
    Ok(())
}
