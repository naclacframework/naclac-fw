use {
    crate::{
        errors::TreasuryError,
        state::{Proposal, Treasury},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Approve {
    pub treasury: Account<Treasury>,

    #[account(mut, treasury = treasury)]
    pub proposal: Account<Proposal>,

    /// SAFETY: the approving members; the handler checks each is a signer, a
    /// member and a first-time approver.
    pub approvers: Remaining<UncheckedAccount>,
}

pub fn approve(ctx: Context<Approve>) -> Result {
    let treasury = &ctx.accounts.treasury;
    let proposal = &mut ctx.accounts.proposal;
    require!(!bool::from(proposal.executed), TreasuryError::AlreadyExecuted);

    for account in ctx.accounts.approvers.as_slice() {
        require!(account.is_signer(), ProgramError::MissingRequiredSignature);
        let member = account.address();
        require!(treasury.members.contains(&member), TreasuryError::NotAMember);
        require!(
            !proposal.approvals.contains(&member),
            TreasuryError::AlreadyApproved
        );
        proposal.approvals.try_push(member)?;
    }
    Ok(())
}
