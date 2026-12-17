use {
    crate::{
        errors::TreasuryError,
        state::{Proposal, Treasury},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Approve<'info> {
    pub treasury: Account<'info, Treasury>,

    #[account(mut, has_one = treasury)]
    pub proposal: Account<'info, Proposal>,
}

pub fn approve(ctx: Context<Approve>) -> Result<()> {
    let treasury = &ctx.accounts.treasury;
    let proposal = &mut ctx.accounts.proposal;
    require!(!proposal.executed, TreasuryError::AlreadyExecuted);

    for account in ctx.remaining_accounts {
        if !account.is_signer {
            return Err(ProgramError::MissingRequiredSignature.into());
        }
        let member = account.key();
        require!(treasury.members.contains(&member), TreasuryError::NotAMember);
        require!(
            !proposal.approvals.contains(&member),
            TreasuryError::AlreadyApproved
        );
        proposal.approvals.push(member);
    }
    Ok(())
}
