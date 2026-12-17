use {
    crate::{errors::LabError, state::Scores},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScores {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = Scores::seeds(authority.address()),
        bump
    )]
    pub scores: Account<Scores>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadScores {
    pub authority: Signer,

    #[account(seeds = Scores::seeds(authority.address()), bump)]
    pub scores: Account<Scores>,
}

#[derive(Accounts)]
pub struct WriteScores {
    pub authority: Signer,

    #[account(mut, seeds = Scores::seeds(authority.address()), bump)]
    pub scores: Account<Scores>,
}

pub fn init_scores(_ctx: Context<InitScores>) -> Result {
    Ok(())
}

pub fn touch_scores(_ctx: Context<ReadScores>) -> Result {
    Ok(())
}

pub fn push_score(ctx: Context<WriteScores>, value: u64) -> Result {
    let scores = &mut ctx.accounts.scores.scores;
    require!(!scores.is_full(), LabError::Full);
    scores.try_push(value)?;
    Ok(())
}

pub fn pop_score(ctx: Context<WriteScores>) -> Result {
    ctx.accounts.scores.scores.pop().ok_or(LabError::Empty)?;
    Ok(())
}

pub fn check_scores(ctx: Context<ReadScores>, len: u8, last: u64) -> Result {
    let scores = &ctx.accounts.scores.scores;
    require!(scores.len() == usize::from(len), LabError::WrongValue);
    require!(len == 0 || scores.last() == Some(last), LabError::WrongValue);
    Ok(())
}
