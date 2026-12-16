use {
    crate::{
        errors::TreasuryError,
        state::{Proposal, Treasury},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Approve {
    #[account(address = proposal.treasury)]
    pub treasury: Account<Treasury>,

    #[account(mut)]
    pub proposal: Account<Proposal>,
}

pub fn approve(accounts: &mut Approve, remaining: &[AccountView]) -> Result<()> {
    let treasury = &accounts.treasury;
    let proposal = &mut accounts.proposal;
    require!(!proposal.executed.get(), TreasuryError::AlreadyExecuted);

    for account in remaining {
        require!(account.is_signer(), ProgramError::MissingRequiredSignature);
        let member = account.address();
        require!(treasury.members.contains(member), TreasuryError::NotAMember);
        require!(
            !proposal.approvals.contains(member),
            TreasuryError::AlreadyApproved
        );
        proposal.approvals.try_push(*member)?;
    }
    Ok(())
}
