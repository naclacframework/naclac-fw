use {
    crate::{errors::LabError, state::Slots},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitSlot<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Slots::INIT_SPACE,
        seeds = [b"slots", authority.key().as_ref()],
        bump
    )]
    pub slot: Account<'info, Slots>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct BumpSlot<'info> {
    pub authority: Signer<'info>,

    #[account(mut, seeds = [b"slots", authority.key().as_ref()], bump)]
    pub slot: Option<Account<'info, Slots>>,
}

#[derive(Accounts)]
pub struct CheckSlot<'info> {
    pub authority: Signer<'info>,

    #[account(seeds = [b"slots", authority.key().as_ref()], bump)]
    pub slot: Account<'info, Slots>,
}

pub fn init_slot(_ctx: Context<InitSlot>) -> Result<()> {
    Ok(())
}

pub fn bump_slot(ctx: Context<BumpSlot>) -> Result<()> {
    if let Some(slot) = ctx.accounts.slot.as_mut() {
        slot.value = slot.value.checked_add(1).ok_or(LabError::Overflow)?;
    }
    Ok(())
}

pub fn check_slot(ctx: Context<CheckSlot>, value: u64) -> Result<()> {
    require!(ctx.accounts.slot.value == value, LabError::WrongValue);
    Ok(())
}
