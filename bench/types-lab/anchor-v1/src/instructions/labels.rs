use {
    crate::{errors::LabError, state::Labels},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitLabels<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Labels::INIT_SPACE,
        seeds = [b"labels", authority.key().as_ref()],
        bump
    )]
    pub labels: Account<'info, Labels>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ReadLabels<'info> {
    pub authority: Signer<'info>,

    #[account(seeds = [b"labels", authority.key().as_ref()], bump)]
    pub labels: Account<'info, Labels>,
}

#[derive(Accounts)]
pub struct WriteLabels<'info> {
    pub authority: Signer<'info>,

    #[account(mut, seeds = [b"labels", authority.key().as_ref()], bump)]
    pub labels: Account<'info, Labels>,
}

pub fn init_labels(_ctx: Context<InitLabels>) -> Result<()> {
    Ok(())
}

pub fn touch_labels(_ctx: Context<ReadLabels>) -> Result<()> {
    Ok(())
}

pub fn set_label(ctx: Context<WriteLabels>, len: u8, text: [u8; 8]) -> Result<()> {
    if usize::from(len) > text.len() {
        return Err(ProgramError::InvalidInstructionData.into());
    }
    let label =
        core::str::from_utf8(&text[..usize::from(len)]).map_err(|_| LabError::InvalidText)?;
    ctx.accounts.labels.label = label.to_owned();
    Ok(())
}

pub fn clear_label(ctx: Context<WriteLabels>) -> Result<()> {
    ctx.accounts.labels.label.clear();
    Ok(())
}

pub fn check_label(ctx: Context<ReadLabels>, len: u8, text: [u8; 8]) -> Result<()> {
    if usize::from(len) > text.len() {
        return Err(ProgramError::InvalidInstructionData.into());
    }
    require!(
        ctx.accounts.labels.label.as_bytes() == &text[..usize::from(len)],
        LabError::WrongValue
    );
    Ok(())
}
