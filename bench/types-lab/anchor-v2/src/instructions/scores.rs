use {
    crate::{errors::LabError, state::Scores},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScores {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = [b"scores", authority.address().as_ref()],
        bump
    )]
    pub scores: Account<Scores>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadScores {
    pub authority: Signer,

    #[account(seeds = [b"scores", authority.address().as_ref()], bump)]
    pub scores: Account<Scores>,
}

#[derive(Accounts)]
pub struct WriteScores {
    pub authority: Signer,

    #[account(mut, seeds = [b"scores", authority.address().as_ref()], bump)]
    pub scores: Account<Scores>,
}

pub fn init_scores(_ctx: &mut Context<InitScores>) -> Result<()> {
    Ok(())
}

pub fn touch_scores(_ctx: &mut Context<ReadScores>) -> Result<()> {
    Ok(())
}

pub fn push_score(ctx: &mut Context<WriteScores>, value: u64) -> Result<()> {
    let scores = &mut ctx.accounts.scores.scores;
    require!(!scores.is_full(), LabError::Full);
    scores.try_push(PodU64::from(value))?;
    Ok(())
}

pub fn pop_score(ctx: &mut Context<WriteScores>) -> Result<()> {
    ctx.accounts.scores.scores.pop().ok_or(LabError::Empty)?;
    Ok(())
}

pub fn check_scores(ctx: &mut Context<ReadScores>, len: u8, last: u64) -> Result<()> {
    let scores = &ctx.accounts.scores.scores;
    require!(scores.len() == usize::from(len), LabError::WrongValue);
    require!(
        len == 0 || scores.last().map(|value| value.get()) == Some(last),
        LabError::WrongValue
    );
    Ok(())
}
