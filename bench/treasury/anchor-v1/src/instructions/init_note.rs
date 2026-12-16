use {crate::state::Note, anchor_lang::prelude::*};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct InitNote<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Note::INIT_SPACE,
        seeds = [b"note", authority.key().as_ref(), &id.to_le_bytes()],
        bump
    )]
    pub note: Account<'info, Note>,

    pub system_program: Program<'info, System>,
}

pub fn init_note(ctx: Context<InitNote>, id: u64) -> Result<()> {
    let note = &mut ctx.accounts.note;
    note.authority = ctx.accounts.authority.key();
    note.id = id;
    note.bump = ctx.bumps.note;
    Ok(())
}
