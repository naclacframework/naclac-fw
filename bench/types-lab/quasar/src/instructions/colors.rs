use {
    crate::{
        errors::LabError,
        state::{Color, Colors},
    },
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitColors {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, init, payer = authority, address = Colors::seeds(authority.address()))]
    pub colors: Account<Colors>,

    pub system_program: Program<SystemProgram>,
}

#[derive(Accounts)]
pub struct ReadColors {
    pub authority: Signer,

    #[account(address = Colors::seeds(authority.address()))]
    pub colors: Account<Colors>,
}

#[derive(Accounts)]
pub struct WriteColors {
    pub authority: Signer,

    #[account(mut, address = Colors::seeds(authority.address()))]
    pub colors: Account<Colors>,
}

pub fn init_colors(_accounts: &mut InitColors) -> Result<(), ProgramError> {
    Ok(())
}

pub fn touch_colors(_accounts: &mut ReadColors) -> Result<(), ProgramError> {
    Ok(())
}

pub fn set_color(accounts: &mut WriteColors, color: Color) -> Result<(), ProgramError> {
    accounts.colors.color = color.to_zc();
    Ok(())
}

pub fn check_color(accounts: &mut ReadColors, color: Color) -> Result<(), ProgramError> {
    require!(
        Color::from_zc(&accounts.colors.color) == color,
        LabError::WrongValue
    );
    Ok(())
}
