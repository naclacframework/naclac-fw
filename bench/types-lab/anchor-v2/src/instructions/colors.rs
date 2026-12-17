use {
    crate::{
        errors::LabError,
        state::{Color, Colors, PodColor},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitColors {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = [b"colors", authority.address().as_ref()],
        bump
    )]
    pub colors: Account<Colors>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadColors {
    pub authority: Signer,

    #[account(seeds = [b"colors", authority.address().as_ref()], bump)]
    pub colors: Account<Colors>,
}

#[derive(Accounts)]
pub struct WriteColors {
    pub authority: Signer,

    #[account(mut, seeds = [b"colors", authority.address().as_ref()], bump)]
    pub colors: Account<Colors>,
}

fn color_from(value: u8) -> Result<Color> {
    match value {
        0 => Ok(Color::Red),
        1 => Ok(Color::Green),
        7 => Ok(Color::Blue),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}

pub fn init_colors(_ctx: &mut Context<InitColors>) -> Result<()> {
    Ok(())
}

pub fn touch_colors(_ctx: &mut Context<ReadColors>) -> Result<()> {
    Ok(())
}

pub fn set_color(ctx: &mut Context<WriteColors>, color: u8) -> Result<()> {
    ctx.accounts.colors.color = PodColor::from(color_from(color)?);
    Ok(())
}

pub fn check_color(ctx: &mut Context<ReadColors>, color: u8) -> Result<()> {
    require!(
        ctx.accounts.colors.color == color_from(color)?,
        LabError::WrongValue
    );
    Ok(())
}
