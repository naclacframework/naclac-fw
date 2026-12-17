use {
    crate::{errors::LabError, state::Labels},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitLabels {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, init, payer = authority, address = Labels::seeds(authority.address()))]
    pub labels: Account<Labels>,

    pub system_program: Program<SystemProgram>,
}

#[derive(Accounts)]
pub struct ReadLabels {
    pub authority: Signer,

    #[account(address = Labels::seeds(authority.address()))]
    pub labels: Account<Labels>,
}

#[derive(Accounts)]
pub struct WriteLabels {
    pub authority: Signer,

    #[account(mut, address = Labels::seeds(authority.address()))]
    pub labels: Account<Labels>,
}

pub fn init_labels(_accounts: &mut InitLabels) -> Result<(), ProgramError> {
    Ok(())
}

pub fn touch_labels(_accounts: &mut ReadLabels) -> Result<(), ProgramError> {
    Ok(())
}

pub fn set_label(accounts: &mut WriteLabels, len: u8, text: [u8; 8]) -> Result<(), ProgramError> {
    if usize::from(len) > text.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let label =
        core::str::from_utf8(&text[..usize::from(len)]).map_err(|_| LabError::InvalidText)?;
    accounts.labels.label.try_set(label)?;
    Ok(())
}

pub fn clear_label(accounts: &mut WriteLabels) -> Result<(), ProgramError> {
    accounts.labels.label.clear();
    Ok(())
}

pub fn check_label(accounts: &mut ReadLabels, len: u8, text: [u8; 8]) -> Result<(), ProgramError> {
    if usize::from(len) > text.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    require!(
        accounts.labels.label.as_bytes() == &text[..usize::from(len)],
        LabError::WrongValue
    );
    Ok(())
}
