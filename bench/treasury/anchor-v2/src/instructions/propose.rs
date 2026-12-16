use {
    crate::{
        errors::TreasuryError,
        state::{Note, Proposal, Status, Treasury},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(_id: u64)]
pub struct Propose {
    #[account(mut)]
    pub proposer: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,

    #[account(
        init,
        payer = proposer,
        seeds = [b"proposal", treasury.address().as_ref(), &_id.to_le_bytes()],
        bump
    )]
    pub proposal: Account<Proposal>,

    #[account(mut)]
    pub note: Option<Account<Note>>,

    pub system_program: Program<System>,
}

pub fn propose(
    ctx: &mut Context<Propose>,
    id: u64,
    recipient: Address,
    amount: u64,
    deadline: i64,
) -> Result<()> {
    let proposer = *ctx.accounts.proposer.address();

    let treasury = &mut ctx.accounts.treasury;
    require!(
        Status::from_stored(treasury.status)? == Status::Active,
        TreasuryError::Paused
    );
    require!(
        treasury.members.contains(&proposer),
        TreasuryError::NotAMember
    );
    require!(
        id == treasury.next_id.get(),
        TreasuryError::InvalidProposalId
    );
    require!(amount > 0, TreasuryError::ZeroAmount);
    require!(
        deadline > Clock::get()?.unix_timestamp,
        TreasuryError::DeadlinePassed
    );
    treasury.next_id = PodU64::from(id.checked_add(1).ok_or(TreasuryError::Overflow)?);

    let proposal = &mut ctx.accounts.proposal;
    proposal.treasury = *ctx.accounts.treasury.address();
    proposal.id = PodU64::from(id);
    proposal.proposer = proposer;
    proposal.recipient = recipient;
    proposal.amount = PodU64::from(amount);
    proposal.deadline = PodI64::from(deadline);
    proposal.bump = ctx.bumps.proposal;

    if let Some(note) = ctx.accounts.note.as_mut() {
        require!(note.authority == proposer, TreasuryError::NotNoteAuthority);
        note.count = note
            .count
            .checked_add(1u64)
            .ok_or(TreasuryError::Overflow)?;
    }
    Ok(())
}
