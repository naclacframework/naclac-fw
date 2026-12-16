use {
    crate::{
        errors::TreasuryError,
        events::ProposalExecuted,
        state::{Proposal, Status, Treasury},
    },
    anchor_lang::{
        prelude::*,
        system_program::{self, Transfer},
    },
};

#[event_cpi]
#[derive(Accounts)]
pub struct Execute {
    pub executor: Signer,

    #[account(mut, address = proposal.treasury)]
    pub treasury: Account<Treasury>,

    #[account(mut)]
    pub proposal: Account<Proposal>,

    #[account(
        mut,
        seeds = [b"vault", treasury.address().as_ref()],
        bump = treasury.vault_bump
    )]
    pub vault: UncheckedAccount,

    #[account(mut, address = proposal.recipient)]
    pub recipient: UncheckedAccount,

    pub system_program: Program<System>,
}

pub fn execute(ctx: &mut Context<Execute>) -> Result<u64> {
    require!(
        ctx.accounts.recipient.address() != ctx.accounts.vault.address(),
        ProgramError::InvalidArgument
    );

    let treasury_address = *ctx.accounts.treasury.address();
    let vault_bump = [ctx.accounts.treasury.vault_bump];

    let treasury = &mut ctx.accounts.treasury;
    let proposal = &mut ctx.accounts.proposal;
    require!(
        Status::from_stored(treasury.status)? == Status::Active,
        TreasuryError::Paused
    );
    require!(
        treasury.members.contains(ctx.accounts.executor.address()),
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
        Clock::get()?.unix_timestamp <= proposal.deadline.get(),
        TreasuryError::DeadlinePassed
    );

    let amount = proposal.amount.get();
    treasury.total_deposited = treasury
        .total_deposited
        .checked_sub(amount)
        .ok_or(TreasuryError::InsufficientFunds)?;
    proposal.executed = PodBool::from(true);
    let id = proposal.id.get();
    let recipient = proposal.recipient;

    let seeds: [&[u8]; 3] = [b"vault", treasury_address.as_ref(), &vault_bump];
    let signer_seeds = &[&seeds[..]];
    let cpi_accounts = Transfer {
        from: ctx.accounts.vault.cpi_handle_mut(),
        to: ctx.accounts.recipient.cpi_handle_mut(),
    };
    let cpi_ctx = CpiContext::<_, 2>::new_with_signer(
        ctx.accounts.system_program.address(),
        cpi_accounts,
        signer_seeds,
    );
    system_program::transfer(cpi_ctx, amount)?;

    emit_cpi!(ProposalExecuted {
        id,
        amount,
        recipient,
    });

    Ok(ctx.accounts.vault.account().lamports())
}
