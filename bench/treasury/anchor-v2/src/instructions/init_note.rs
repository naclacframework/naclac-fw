use {crate::state::Note, anchor_lang::prelude::*};

#[derive(Accounts)]
#[instruction(_id: u64)]
pub struct InitNote {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = [b"note", authority.address().as_ref(), &_id.to_le_bytes()],
        bump
    )]
    pub note: Account<Note>,

    pub system_program: Program<System>,
}

pub fn init_note(ctx: &mut Context<InitNote>, id: u64) -> Result<()> {
    let note = &mut ctx.accounts.note;
    note.authority = *ctx.accounts.authority.address();
    note.id = PodU64::from(id);
    note.bump = ctx.bumps.note;
    Ok(())
}
