use {
    crate::{
        errors::TreasuryError,
        events::ProposalExecuted,
        state::{Proposal, Status, Treasury, VaultPda},
        EventAuthority, QuasarTreasury,
    },
    quasar_lang::{
        prelude::*,
        sysvars::{clock::Clock, Sysvar as _},
    },
};

#[derive(Accounts)]
pub struct Execute {
    pub executor: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,

    #[account(mut, has_one(treasury), has_one(recipient))]
    pub proposal: Account<Proposal>,

    #[account(mut, address = VaultPda::seeds(treasury.address()))]
    pub vault: UncheckedAccount,

    #[account(mut)]
    pub recipient: UncheckedAccount,

    pub system_program: Program<SystemProgram>,
    pub event_authority: EventAuthority,
    pub program: Program<QuasarTreasury>,
}

pub fn execute(accounts: &mut Execute, bumps: &ExecuteBumps) -> Result<u64, ProgramError> {
    let treasury = &mut accounts.treasury;
    let proposal = &mut accounts.proposal;
    require!(
        Status::from_zc(&treasury.status) == Status::Active,
        TreasuryError::Paused
    );
    require!(
        treasury.members.contains(accounts.executor.address()),
        TreasuryError::NotAMember
    );
    require!(!proposal.executed.get(), TreasuryError::AlreadyExecuted);
    let member_approvals = proposal
        .approvals
        .iter()
        .filter(|approval| treasury.members.contains(*approval))
        .count();
    require!(
        member_approvals >= usize::from(treasury.threshold),
        TreasuryError::NotEnoughApprovals
    );
    require!(
        Clock::get()?.unix_timestamp.get() <= proposal.deadline.get(),
        TreasuryError::DeadlinePassed
    );

    let amount = proposal.amount.get();
    let total = treasury
        .total_deposited
        .checked_sub(amount)
        .ok_or(TreasuryError::InsufficientFunds)?;
    treasury.total_deposited = total;
    proposal.executed.set(true);
    let id = proposal.id.get();
    let recipient = proposal.recipient;

    let vault_signer = accounts.vault_signer(bumps);
    accounts
        .system_program
        .transfer(&accounts.vault, &accounts.recipient, amount)
        .invoke_signed(&vault_signer)?;

    accounts.program.emit_event(
        &ProposalExecuted {
            id,
            amount,
            recipient,
        },
        &accounts.event_authority,
        crate::EventAuthority::BUMP,
    )?;

    Ok(accounts.vault.to_account_view().lamports())
}
