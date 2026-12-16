use {
    crate::{
        errors::TreasuryError,
        state::{Proposal, Treasury},
    },
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Approve {
    pub treasury: Account<Treasury>,

    #[account(mut, has_one(treasury))]
    pub proposal: Account<Proposal>,
}

pub fn approve(accounts: &mut Approve, signers: Remaining<Signer, 5>) -> Result<(), ProgramError> {
    let treasury = &accounts.treasury;
    let proposal = &mut accounts.proposal;
    require!(!proposal.executed.get(), TreasuryError::AlreadyExecuted);

    for signer in signers.iter() {
        let member = *signer.address();
        require!(treasury.members.contains(&member), TreasuryError::NotAMember);
        require!(
            !proposal.approvals.contains(&member),
            TreasuryError::AlreadyApproved
        );
        proposal.approvals.try_push(member)?;
    }
    Ok(())
}
