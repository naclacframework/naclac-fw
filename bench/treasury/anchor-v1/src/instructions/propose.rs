use {
    crate::{
        errors::TreasuryError,
        state::{Note, Proposal, Status, Treasury},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Propose<'info> {
    #[account(mut)]
    pub proposer: Signer<'info>,

    #[account(mut)]
    pub treasury: Account<'info, Treasury>,

    #[account(
        init,
        payer = proposer,
        space = 8 + Proposal::INIT_SPACE,
        seeds = [b"proposal", treasury.key().as_ref(), &id.to_le_bytes()],
        bump
    )]
    pub proposal: Account<'info, Proposal>,

    #[account(mut)]
    pub note: Option<Account<'info, Note>>,

    pub system_program: Program<'info, System>,
}

pub fn propose(
    ctx: Context<Propose>,
    id: u64,
    recipient: Pubkey,
    amount: u64,
    deadline: i64,
) -> Result<()> {
    let proposer = ctx.accounts.proposer.key();

    let treasury = &mut ctx.accounts.treasury;
    require!(treasury.status == Status::Active, TreasuryError::Paused);
    require!(treasury.members.contains(&proposer), TreasuryError::NotAMember);
    require!(id == treasury.next_id, TreasuryError::InvalidProposalId);
    require!(amount > 0, TreasuryError::ZeroAmount);
    require!(
        deadline > Clock::get()?.unix_timestamp,
        TreasuryError::DeadlinePassed
    );
    treasury.next_id = id.checked_add(1).ok_or(TreasuryError::Overflow)?;

    let proposal = &mut ctx.accounts.proposal;
    proposal.treasury = treasury.key();
    proposal.id = id;
    proposal.proposer = proposer;
    proposal.recipient = recipient;
    proposal.amount = amount;
    proposal.deadline = deadline;
    proposal.bump = ctx.bumps.proposal;

    if let Some(note) = ctx.accounts.note.as_mut() {
        require!(note.authority == proposer, TreasuryError::NotNoteAuthority);
        note.count = note.count.checked_add(1).ok_or(TreasuryError::Overflow)?;
    }
    Ok(())
}
