use {
    crate::{
        errors::LabError,
        state::{Action, Actions},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitActions {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = Actions::seeds(authority.address()),
        bump
    )]
    pub actions: Account<Actions>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct ReadActions {
    pub authority: Signer,

    #[account(seeds = Actions::seeds(authority.address()), bump)]
    pub actions: Account<Actions>,
}

#[derive(Accounts)]
pub struct WriteActions {
    pub authority: Signer,

    #[account(mut, seeds = Actions::seeds(authority.address()), bump)]
    pub actions: Account<Actions>,
}

fn action_from(kind: u8, fee_bps: u16, amount: u64, to: Address) -> Result<Action> {
    require!(kind <= 2, NaclacError::InvalidInstructionData);
    Ok(match kind {
        0 => Action::Pause,
        1 => Action::SetFee { fee_bps },
        _ => Action::Transfer { amount, to },
    })
}

pub fn init_actions(_ctx: Context<InitActions>) -> Result {
    Ok(())
}

pub fn touch_actions(_ctx: Context<ReadActions>) -> Result {
    Ok(())
}

pub fn set_action(
    ctx: Context<WriteActions>,
    kind: u8,
    fee_bps: u16,
    amount: u64,
    to: Address,
) -> Result {
    let action = action_from(kind, fee_bps, amount, to)?;
    ctx.accounts.actions.action.set(action);
    Ok(())
}

pub fn check_action(
    ctx: Context<ReadActions>,
    kind: u8,
    fee_bps: u16,
    amount: u64,
    to: Address,
) -> Result {
    let expected = action_from(kind, fee_bps, amount, to)?;
    require!(ctx.accounts.actions.action.get()? == expected, LabError::WrongValue);
    Ok(())
}
