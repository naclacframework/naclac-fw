use {
    crate::{errors::LabError, state::Scores},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitScores<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Scores::INIT_SPACE,
        seeds = [b"scores", authority.key().as_ref()],
        bump
    )]
    pub scores: Account<'info, Scores>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ReadScores<'info> {
    pub authority: Signer<'info>,

    #[account(seeds = [b"scores", authority.key().as_ref()], bump)]
    pub scores: Account<'info, Scores>,
}

#[derive(Accounts)]
pub struct WriteScores<'info> {
    pub authority: Signer<'info>,

    #[account(mut, seeds = [b"scores", authority.key().as_ref()], bump)]
    pub scores: Account<'info, Scores>,
}

pub fn init_scores(_ctx: Context<InitScores>) -> Result<()> {
    Ok(())
}

pub fn touch_scores(_ctx: Context<ReadScores>) -> Result<()> {
    Ok(())
}

pub fn push_score(ctx: Context<WriteScores>, value: u64) -> Result<()> {
    let scores = &mut ctx.accounts.scores.scores;
    require!(scores.len() < 4, LabError::Full);
    scores.push(value);
    Ok(())
}

pub fn pop_score(ctx: Context<WriteScores>) -> Result<()> {
    ctx.accounts.scores.scores.pop().ok_or(LabError::Empty)?;
    Ok(())
}

pub fn check_scores(ctx: Context<ReadScores>, len: u8, last: u64) -> Result<()> {
    let scores = &ctx.accounts.scores.scores;
    require!(scores.len() == usize::from(len), LabError::WrongValue);
    require!(len == 0 || scores.last() == Some(&last), LabError::WrongValue);
    Ok(())
}
