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
pub struct Execute<'info> {
    pub executor: Signer<'info>,

    #[account(mut)]
    pub treasury: Account<'info, Treasury>,

    #[account(mut, has_one = treasury, has_one = recipient)]
    pub proposal: Account<'info, Proposal>,

    /// CHECK: a lamport-only PDA with no data, checked by `seeds` against the stored vault bump.
    #[account(
        mut,
        seeds = [b"vault", treasury.key().as_ref()],
        bump = treasury.vault_bump
    )]
    pub vault: UncheckedAccount<'info>,

    /// CHECK: only the destination of lamports, checked against the proposal's recipient.
    #[account(mut)]
    pub recipient: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

pub fn execute(ctx: Context<Execute>) -> Result<u64> {
    require_keys_neq!(
        ctx.accounts.recipient.key(),
        ctx.accounts.vault.key(),
        anchor_lang::error::ErrorCode::ConstraintDuplicateMutableAccount
    );

    let treasury_key = ctx.accounts.treasury.key();
    let vault_bump = [ctx.accounts.treasury.vault_bump];
    let executor = ctx.accounts.executor.key();

    let treasury = &mut ctx.accounts.treasury;
    let proposal = &mut ctx.accounts.proposal;
    require!(treasury.status == Status::Active, TreasuryError::Paused);
    require!(treasury.members.contains(&executor), TreasuryError::NotAMember);
    require!(!proposal.executed, TreasuryError::AlreadyExecuted);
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
        Clock::get()?.unix_timestamp <= proposal.deadline,
        TreasuryError::DeadlinePassed
    );

    let amount = proposal.amount;
    treasury.total_deposited = treasury
        .total_deposited
        .checked_sub(amount)
        .ok_or(TreasuryError::InsufficientFunds)?;
    proposal.executed = true;
    let id = proposal.id;
    let recipient = proposal.recipient;

    let seeds: &[&[u8]] = &[b"vault", treasury_key.as_ref(), &vault_bump];
    let signer_seeds = &[seeds];
    system_program::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.system_program.key(),
            Transfer {
                from: ctx.accounts.vault.to_account_info(),
                to: ctx.accounts.recipient.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
    )?;

    emit_cpi!(ProposalExecuted {
        id,
        amount,
        recipient,
    });

    Ok(ctx.accounts.vault.lamports())
}
