use {
    crate::{errors::TreasuryError, state::Proposal},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CloseProposal {
    #[account(mut, address = proposal.proposer)]
    pub proposer: Signer,

    #[account(mut, close = proposer)]
    pub proposal: Account<Proposal>,
}

pub fn close_proposal(ctx: &mut Context<CloseProposal>) -> Result<()> {
    require!(
        ctx.accounts.proposal.executed.get(),
        TreasuryError::NotExecuted
    );
    Ok(())
}
