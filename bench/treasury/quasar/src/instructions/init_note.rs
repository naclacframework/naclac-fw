use {crate::state::Note, quasar_lang::prelude::*};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct InitNote {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, init, payer = authority, address = Note::seeds(authority.address(), id))]
    pub note: Account<Note>,

    pub system_program: Program<SystemProgram>,
}

pub fn init_note(
    accounts: &mut InitNote,
    bumps: &InitNoteBumps,
    id: u64,
) -> Result<(), ProgramError> {
    let note = &mut accounts.note;
    note.authority = *accounts.authority.address();
    note.id = id.into();
    note.bump = bumps.note;
    Ok(())
}
