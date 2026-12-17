use {
    crate::{
        errors::LabError,
        state::{Color, Colors},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitColors {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = Colors::seeds(authority.address()),
        bump
    )]
    pub colors: Account<Colors>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadColors {
    pub authority: Signer,

    #[account(seeds = Colors::seeds(authority.address()), bump)]
    pub colors: Account<Colors>,
}

#[derive(Accounts)]
pub struct WriteColors {
    pub authority: Signer,

    #[account(mut, seeds = Colors::seeds(authority.address()), bump)]
    pub colors: Account<Colors>,
}

pub fn init_colors(_ctx: Context<InitColors>) -> Result {
    Ok(())
}

pub fn touch_colors(_ctx: Context<ReadColors>) -> Result {
    Ok(())
}

pub fn set_color(ctx: Context<WriteColors>, color: Color) -> Result {
    ctx.accounts.colors.color.set(color);
    Ok(())
}

pub fn check_color(ctx: Context<ReadColors>, color: Color) -> Result {
    require!(ctx.accounts.colors.color.get()? == color, LabError::WrongValue);
    Ok(())
}
