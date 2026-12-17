use {
    crate::{errors::LabError, state::Labels},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitLabels {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = Labels::seeds(authority.address()),
        bump
    )]
    pub labels: Account<Labels>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadLabels {
    pub authority: Signer,

    #[account(seeds = Labels::seeds(authority.address()), bump)]
    pub labels: Account<Labels>,
}

#[derive(Accounts)]
pub struct WriteLabels {
    pub authority: Signer,

    #[account(mut, seeds = Labels::seeds(authority.address()), bump)]
    pub labels: Account<Labels>,
}

pub fn init_labels(_ctx: Context<InitLabels>) -> Result {
    Ok(())
}

pub fn touch_labels(_ctx: Context<ReadLabels>) -> Result {
    Ok(())
}

pub fn set_label(ctx: Context<WriteLabels>, len: u8, text: [u8; 8]) -> Result {
    require!(usize::from(len) <= text.len(), NaclacError::InvalidInstructionData);
    let label = core::str::from_utf8(&text[..usize::from(len)])
        .map_err(|_| LabError::InvalidText)?;
    ctx.accounts.labels.label.try_set(label)?;
    Ok(())
}

pub fn clear_label(ctx: Context<WriteLabels>) -> Result {
    ctx.accounts.labels.label.clear();
    Ok(())
}

pub fn check_label(ctx: Context<ReadLabels>, len: u8, text: [u8; 8]) -> Result {
    require!(usize::from(len) <= text.len(), NaclacError::InvalidInstructionData);
    require!(
        ctx.accounts.labels.label.as_bytes() == &text[..usize::from(len)],
        LabError::WrongValue
    );
    Ok(())
}
