use {
    crate::{errors::LabError, state::Scores},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScores {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, init, payer = authority, address = Scores::seeds(authority.address()))]
    pub scores: Account<Scores>,

    pub system_program: Program<SystemProgram>,
}

#[derive(Accounts)]
pub struct ReadScores {
    pub authority: Signer,

    #[account(address = Scores::seeds(authority.address()))]
    pub scores: Account<Scores>,
}

#[derive(Accounts)]
pub struct WriteScores {
    pub authority: Signer,

    #[account(mut, address = Scores::seeds(authority.address()))]
    pub scores: Account<Scores>,
}

pub fn init_scores(_accounts: &mut InitScores) -> Result<(), ProgramError> {
    Ok(())
}

pub fn touch_scores(_accounts: &mut ReadScores) -> Result<(), ProgramError> {
    Ok(())
}

pub fn push_score(accounts: &mut WriteScores, value: u64) -> Result<(), ProgramError> {
    let scores = &mut accounts.scores.scores;
    require!(scores.len() < 4, LabError::Full);
    scores.try_push(value.into())?;
    Ok(())
}

pub fn pop_score(accounts: &mut WriteScores) -> Result<(), ProgramError> {
    accounts.scores.scores.pop().ok_or(LabError::Empty)?;
    Ok(())
}

pub fn check_scores(accounts: &mut ReadScores, len: u8, last: u64) -> Result<(), ProgramError> {
    let scores = &accounts.scores.scores;
    require!(scores.len() == usize::from(len), LabError::WrongValue);
    require!(
        len == 0 || scores.last().map(|stored| stored.get()) == Some(last),
        LabError::WrongValue
    );
    Ok(())
}
