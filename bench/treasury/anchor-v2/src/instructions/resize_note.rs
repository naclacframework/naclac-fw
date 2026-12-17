use {crate::state::Note, anchor_lang::prelude::*};

#[derive(Accounts)]
#[instruction(_new_space: u64)]
pub struct ResizeNote {
    #[account(mut, address = note.authority)]
    pub authority: Signer,

    #[account(
        mut,
        realloc = _new_space as usize,
        realloc_payer = authority,
        realloc_zero = true
    )]
    pub note: Account<Note>,

    pub system_program: Program<System>,
}

pub fn resize_note(_ctx: &mut Context<ResizeNote>, _new_space: u64) -> Result<()> {
    Ok(())
}
