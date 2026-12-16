use {
    crate::{
        errors::TreasuryError,
        state::{Note, NOTE_SIZE},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(new_space: u64)]
pub struct ResizeNote {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        authority = authority,
        realloc = new_space as usize,
        realloc::payer = authority
    )]
    pub note: Account<Note>,

    pub system_program: Program<System>,
}

pub fn resize_note(_ctx: Context<ResizeNote>, new_space: u64) -> Result {
    require!(new_space >= NOTE_SIZE, TreasuryError::InvalidSpace);
    Ok(())
}
