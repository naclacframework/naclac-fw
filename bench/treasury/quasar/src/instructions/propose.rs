use {
    crate::{
        errors::TreasuryError,
        state::{Note, Proposal, Status, Treasury},
    },
    quasar_lang::{
        prelude::*,
        sysvars::{clock::Clock, Sysvar as _},
    },
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct Propose {
    #[account(mut)]
    pub proposer: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,

    #[account(mut, init, payer = proposer, address = Proposal::seeds(treasury.address(), id))]
    pub proposal: Account<Proposal>,

    #[account(mut)]
    pub note: Option<Account<Note>>,

    pub system_program: Program<SystemProgram>,
}

pub fn propose(
    accounts: &mut Propose,
    bumps: &ProposeBumps,
    id: u64,
    recipient: Address,
    amount: u64,
    deadline: i64,
) -> Result<(), ProgramError> {
    let proposer = *accounts.proposer.address();

    let treasury = &mut accounts.treasury;
    require!(
        Status::from_zc(&treasury.status) == Status::Active,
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
        deadline > Clock::get()?.unix_timestamp.get(),
        TreasuryError::DeadlinePassed
    );
    let next_id = id.checked_add(1).ok_or(TreasuryError::Overflow)?;
    treasury.next_id = next_id.into();

    let proposal = &mut accounts.proposal;
    proposal.treasury = *accounts.treasury.address();
    proposal.id = id.into();
    proposal.proposer = proposer;
    proposal.recipient = recipient;
    proposal.amount = amount.into();
    proposal.deadline = deadline.into();
    proposal.bump = bumps.proposal;

    if let Some(note) = accounts.note.as_mut() {
        require!(note.authority == proposer, TreasuryError::NotNoteAuthority);
        let count = note
            .count
            .checked_add(1u64)
            .ok_or(TreasuryError::Overflow)?;
        note.count = count;
    }
    Ok(())
}
