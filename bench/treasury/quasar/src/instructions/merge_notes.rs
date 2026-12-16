use {
    crate::{errors::TreasuryError, state::Note},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct MergeNotes {
    pub authority: Signer,

    #[account(mut, has_one(authority))]
    pub from: Account<Note>,

    #[account(mut, has_one(authority))]
    pub to: Account<Note>,
}

pub fn merge_notes(accounts: &mut MergeNotes, amount: u64) -> Result<(), ProgramError> {
    let from = &mut accounts.from;
    let to = &mut accounts.to;
    require!(from.count.get() >= amount, TreasuryError::InsufficientCount);
    from.count -= amount;
    let count = to
        .count
        .checked_add(amount)
        .ok_or(TreasuryError::Overflow)?;
    to.count = count;
    Ok(())
}
