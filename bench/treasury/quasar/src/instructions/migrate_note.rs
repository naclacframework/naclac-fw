use {
    crate::state::{Note, NoteV2, NoteV2Data},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct MigrateNote {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, has_one(authority))]
    pub note: Migration<Note, NoteV2>,

    pub system_program: Program<SystemProgram>,
}

pub fn migrate_note(accounts: &mut MigrateNote, limit: u64) -> Result<(), ProgramError> {
    let note = &accounts.note;
    let data = NoteV2Data {
        authority: note.authority,
        id: note.id,
        count: note.count,
        limit: limit.into(),
        bump: note.bump,
    };
    accounts.note.migrate(&accounts.authority, data)?;
    Ok(())
}
