use {
    crate::{
        errors::LabError,
        state::{Color, Colors},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitColors<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Colors::INIT_SPACE,
        seeds = [b"colors", authority.key().as_ref()],
        bump
    )]
    pub colors: Account<'info, Colors>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ReadColors<'info> {
    pub authority: Signer<'info>,

    #[account(seeds = [b"colors", authority.key().as_ref()], bump)]
    pub colors: Account<'info, Colors>,
}

#[derive(Accounts)]
pub struct WriteColors<'info> {
    pub authority: Signer<'info>,

    #[account(mut, seeds = [b"colors", authority.key().as_ref()], bump)]
    pub colors: Account<'info, Colors>,
}

pub fn init_colors(_ctx: Context<InitColors>) -> Result<()> {
    Ok(())
}

pub fn touch_colors(_ctx: Context<ReadColors>) -> Result<()> {
    Ok(())
}

pub fn set_color(ctx: Context<WriteColors>, color: Color) -> Result<()> {
    ctx.accounts.colors.color = color;
    Ok(())
}

pub fn check_color(ctx: Context<ReadColors>, color: Color) -> Result<()> {
    require!(ctx.accounts.colors.color == color, LabError::WrongValue);
    Ok(())
}
