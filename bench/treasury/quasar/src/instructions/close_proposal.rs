use {
    crate::{errors::TreasuryError, state::Proposal},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CloseProposal {
    #[account(mut)]
    pub proposer: Signer,

    #[account(mut, has_one(proposer), close(dest = proposer))]
    pub proposal: Account<Proposal>,
}

pub fn close_proposal(accounts: &mut CloseProposal) -> Result<(), ProgramError> {
    require!(accounts.proposal.executed.get(), TreasuryError::NotExecuted);
    Ok(())
}
