use {
    crate::{
        errors::TreasuryError,
        state::{Note, NOTE_SIZE},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(new_space: u64)]
pub struct ResizeNote<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        has_one = authority,
        realloc = new_space as usize,
        realloc::payer = authority,
        realloc::zero = true
    )]
    pub note: Account<'info, Note>,

    pub system_program: Program<'info, System>,
}

pub fn resize_note(_ctx: Context<ResizeNote>, new_space: u64) -> Result<()> {
    require!(new_space >= NOTE_SIZE, TreasuryError::InvalidSpace);
    Ok(())
}
