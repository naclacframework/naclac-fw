use {
    crate::{errors::TreasuryError, state::Treasury},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct RemoveMember<'info> {
    pub admin: Signer<'info>,

    #[account(mut, has_one = admin)]
    pub treasury: Account<'info, Treasury>,
}

pub fn remove_member(ctx: Context<RemoveMember>, member: Pubkey) -> Result<()> {
    let treasury = &mut ctx.accounts.treasury;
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
    treasury.members.remove(index);
    Ok(())
}
