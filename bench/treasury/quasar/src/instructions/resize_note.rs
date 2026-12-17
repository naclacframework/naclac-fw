use {crate::state::Note, quasar_lang::prelude::*};

#[derive(Accounts)]
#[instruction(new_space: u64)]
pub struct ResizeNote {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        has_one(authority),
        realloc = new_space as usize,
        payer = authority
    )]
    pub note: Account<Note>,

    pub system_program: Program<SystemProgram>,
}

pub fn resize_note(_accounts: &mut ResizeNote, _new_space: u64) -> Result<(), ProgramError> {
    Ok(())
}
