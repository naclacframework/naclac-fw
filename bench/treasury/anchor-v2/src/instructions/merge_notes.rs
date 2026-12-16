use {
    crate::{errors::TreasuryError, state::Note},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct MergeNotes {
    #[account(address = from.authority, constraint = to.authority == *authority.address())]
    pub authority: Signer,

    #[account(mut)]
    pub from: Account<Note>,

    #[account(mut)]
    pub to: Account<Note>,
}

pub fn merge_notes(ctx: &mut Context<MergeNotes>, amount: u64) -> Result<()> {
    let from = &mut ctx.accounts.from;
    let to = &mut ctx.accounts.to;
    require!(from.count.get() >= amount, TreasuryError::InsufficientCount);
    from.count = PodU64::from(from.count.get() - amount);
    to.count = to.count.checked_add(amount).ok_or(TreasuryError::Overflow)?;
    Ok(())
}
