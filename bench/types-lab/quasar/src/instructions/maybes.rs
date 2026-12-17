use {
    crate::{errors::LabError, state::Maybes},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitMaybes {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, init, payer = authority, address = Maybes::seeds(authority.address()))]
    pub maybes: Account<Maybes>,

    pub system_program: Program<SystemProgram>,
}

#[derive(Accounts)]
pub struct ReadMaybes {
    pub authority: Signer,

    #[account(address = Maybes::seeds(authority.address()))]
    pub maybes: Account<Maybes>,
}

#[derive(Accounts)]
pub struct WriteMaybes {
    pub authority: Signer,

    #[account(mut, address = Maybes::seeds(authority.address()))]
    pub maybes: Account<Maybes>,
}

pub fn init_maybes(_accounts: &mut InitMaybes) -> Result<(), ProgramError> {
    Ok(())
}

pub fn touch_maybes(_accounts: &mut ReadMaybes) -> Result<(), ProgramError> {
    Ok(())
}

pub fn set_some(accounts: &mut WriteMaybes, value: u64) -> Result<(), ProgramError> {
    accounts.maybes.maybe.set(Some(value.into()));
    Ok(())
}

pub fn clear_maybe(accounts: &mut WriteMaybes) -> Result<(), ProgramError> {
    accounts.maybes.maybe.set(None);
    Ok(())
}

pub fn check_some(accounts: &mut ReadMaybes, value: u64) -> Result<(), ProgramError> {
    require!(
        accounts.maybes.maybe.get().map(|stored| stored.get()) == Some(value),
        LabError::WrongValue
    );
    Ok(())
}

pub fn check_none(accounts: &mut ReadMaybes) -> Result<(), ProgramError> {
    require!(accounts.maybes.maybe.is_none(), LabError::WrongValue);
    Ok(())
}
