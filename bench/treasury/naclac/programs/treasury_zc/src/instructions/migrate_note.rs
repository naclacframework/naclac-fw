use {
    crate::state::{Note, NoteV2},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct MigrateNote {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, authority = authority, realloc::payer = authority)]
    pub note: Migration<Note, NoteV2>,

    pub system_program: Program<System>,
}

pub fn migrate_note(ctx: Context<MigrateNote>, limit: u64) -> Result {
    let note = &mut ctx.accounts.note;
    let (authority, id, count, bump) = (note.authority, note.id, note.count, note.bump);
    note.migrate(NoteV2 {
        authority,
        id,
        count,
        limit,
        bump,
    })?;
    Ok(())
}
