use {
    crate::{errors::TreasuryError, state::Note},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct MergeNotes<'info> {
    pub authority: Signer<'info>,

    #[account(mut, has_one = authority)]
    pub from: Account<'info, Note>,

    #[account(mut, has_one = authority)]
    pub to: Account<'info, Note>,
}

pub fn merge_notes(ctx: Context<MergeNotes>, amount: u64) -> Result<()> {
    let from = &mut ctx.accounts.from;
    let to = &mut ctx.accounts.to;
    require!(from.count >= amount, TreasuryError::InsufficientCount);
    from.count -= amount;
    to.count = to.count.checked_add(amount).ok_or(TreasuryError::Overflow)?;
    Ok(())
}
