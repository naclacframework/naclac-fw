use {
    crate::{
        errors::LabError,
        state::{Action, Actions},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitActions<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Actions::INIT_SPACE,
        seeds = [b"actions", authority.key().as_ref()],
        bump
    )]
    pub actions: Account<'info, Actions>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ReadActions<'info> {
    pub authority: Signer<'info>,

    #[account(seeds = [b"actions", authority.key().as_ref()], bump)]
    pub actions: Account<'info, Actions>,
}

#[derive(Accounts)]
pub struct WriteActions<'info> {
    pub authority: Signer<'info>,

    #[account(mut, seeds = [b"actions", authority.key().as_ref()], bump)]
    pub actions: Account<'info, Actions>,
}

fn action_from(kind: u8, fee_bps: u16, amount: u64, to: Pubkey) -> Result<Action> {
    if kind > 2 {
        return Err(ProgramError::InvalidInstructionData.into());
    }
    Ok(match kind {
        0 => Action::Pause,
        1 => Action::SetFee { fee_bps },
        _ => Action::Transfer { amount, to },
    })
}

pub fn init_actions(_ctx: Context<InitActions>) -> Result<()> {
    Ok(())
}

pub fn touch_actions(_ctx: Context<ReadActions>) -> Result<()> {
    Ok(())
}

pub fn set_action(
    ctx: Context<WriteActions>,
    kind: u8,
    fee_bps: u16,
    amount: u64,
    to: Pubkey,
) -> Result<()> {
    ctx.accounts.actions.action = action_from(kind, fee_bps, amount, to)?;
    Ok(())
}

pub fn check_action(
    ctx: Context<ReadActions>,
    kind: u8,
    fee_bps: u16,
    amount: u64,
    to: Pubkey,
) -> Result<()> {
    let expected = action_from(kind, fee_bps, amount, to)?;
    require!(ctx.accounts.actions.action == expected, LabError::WrongValue);
    Ok(())
}
