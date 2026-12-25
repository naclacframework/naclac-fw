use {
    crate::state::{Note, NoteV2},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct MigrateNote<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        has_one = authority,
        realloc = 8 + NoteV2::INIT_SPACE,
        realloc::payer = authority,
        realloc::zero = false
    )]
    pub note: Migration<'info, Note, NoteV2>,

    pub system_program: Program<'info, System>,
}

pub fn migrate_note(ctx: Context<MigrateNote>, limit: u64) -> Result<()> {
    let note = &mut ctx.accounts.note;
    let (authority, id, count, bump) = (note.authority, note.id, note.count, note.bump);
    note.migrate(NoteV2 {
        authority,
        id,
        count,
        limit,
        bump,
    })
}
