use {
    crate::{errors::LabError, state::Scalars},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScalars {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, init, payer = authority, address = Scalars::seeds(authority.address()))]
    pub scalars: Account<Scalars>,

    pub system_program: Program<SystemProgram>,
}

#[derive(Accounts)]
pub struct ReadScalars {
    pub authority: Signer,

    #[account(address = Scalars::seeds(authority.address()))]
    pub scalars: Account<Scalars>,
}

#[derive(Accounts)]
pub struct WriteScalars {
    pub authority: Signer,

    #[account(mut, address = Scalars::seeds(authority.address()))]
    pub scalars: Account<Scalars>,
}

pub fn init_scalars(_accounts: &mut InitScalars) -> Result<(), ProgramError> {
    Ok(())
}

pub fn touch_scalars(_accounts: &mut ReadScalars) -> Result<(), ProgramError> {
    Ok(())
}

pub fn touch_scalars_mut(_accounts: &mut WriteScalars) -> Result<(), ProgramError> {
    Ok(())
}

pub fn set_u64(accounts: &mut WriteScalars, value: u64) -> Result<(), ProgramError> {
    accounts.scalars.big = value.into();
    Ok(())
}

pub fn check_u64(accounts: &mut ReadScalars, value: u64) -> Result<(), ProgramError> {
    require!(accounts.scalars.big.get() == value, LabError::WrongValue);
    Ok(())
}

pub fn set_u128(accounts: &mut WriteScalars, value: u128) -> Result<(), ProgramError> {
    accounts.scalars.huge = value.into();
    Ok(())
}

pub fn check_u128(accounts: &mut ReadScalars, value: u128) -> Result<(), ProgramError> {
    require!(accounts.scalars.huge.get() == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bool(accounts: &mut WriteScalars, value: u8) -> Result<(), ProgramError> {
    accounts.scalars.flag.set(value == 1);
    Ok(())
}

pub fn check_bool(accounts: &mut ReadScalars, value: u8) -> Result<(), ProgramError> {
    require!(accounts.scalars.flag.get() == (value == 1), LabError::WrongValue);
    Ok(())
}

pub fn set_address(accounts: &mut WriteScalars, value: Address) -> Result<(), ProgramError> {
    accounts.scalars.key = value;
    Ok(())
}

pub fn check_address(accounts: &mut ReadScalars, value: Address) -> Result<(), ProgramError> {
    require!(accounts.scalars.key == value, LabError::WrongValue);
    Ok(())
}

pub fn set_bytes(accounts: &mut WriteScalars, value: [u8; 8]) -> Result<(), ProgramError> {
    accounts.scalars.bytes = value;
    Ok(())
}

pub fn check_bytes(accounts: &mut ReadScalars, value: [u8; 8]) -> Result<(), ProgramError> {
    require!(accounts.scalars.bytes == value, LabError::WrongValue);
    Ok(())
}
