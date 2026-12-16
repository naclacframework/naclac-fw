use {
    crate::{errors::TreasuryError, state::Proposal},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CloseProposal<'info> {
    #[account(mut)]
    pub proposer: Signer<'info>,

    #[account(mut, close = proposer, has_one = proposer)]
    pub proposal: Account<'info, Proposal>,
}

pub fn close_proposal(ctx: Context<CloseProposal>) -> Result<()> {
    require!(ctx.accounts.proposal.executed, TreasuryError::NotExecuted);
    Ok(())
}
