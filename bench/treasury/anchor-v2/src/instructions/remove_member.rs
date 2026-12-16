use {
    crate::{errors::TreasuryError, state::Treasury},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct RemoveMember {
    #[account(address = treasury.admin)]
    pub admin: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,
}

pub fn remove_member(ctx: &mut Context<RemoveMember>, member: Address) -> Result<()> {
    let treasury = &mut ctx.accounts.treasury;
    let Some(index) = treasury
        .members
        .iter()
        .position(|existing| *existing == member)
    else {
        return Err(TreasuryError::NotAMember.into());
    };
    let len = treasury.members.len();
    require!(
        len > usize::from(treasury.threshold),
        TreasuryError::BelowThreshold
    );
    let members = &mut treasury.members;
    members.as_mut_slice().copy_within(index + 1..len, index);
    members[len - 1] = Address::new_from_array([0u8; 32]);
    members.truncate(len - 1);
    Ok(())
}
