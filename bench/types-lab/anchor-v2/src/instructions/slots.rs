use {
    crate::{errors::LabError, state::Slots},
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitSlot {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        init,
        payer = authority,
        seeds = [b"slots", authority.address().as_ref()],
        bump
    )]
    pub slot: Account<Slots>,

    pub system_program: Program<System>,
}

#[derive(Accounts)]
pub struct BumpSlot {
    pub authority: Signer,

    #[account(mut, seeds = [b"slots", authority.address().as_ref()], bump)]
    pub slot: Option<Account<Slots>>,
}

#[derive(Accounts)]
pub struct CheckSlot {
    pub authority: Signer,

    #[account(seeds = [b"slots", authority.address().as_ref()], bump)]
    pub slot: Account<Slots>,
}

pub fn init_slot(_ctx: &mut Context<InitSlot>) -> Result<()> {
    Ok(())
}

pub fn bump_slot(ctx: &mut Context<BumpSlot>) -> Result<()> {
    if let Some(slot) = ctx.accounts.slot.as_mut() {
        slot.value = slot.value.checked_add(1u64).ok_or(LabError::Overflow)?;
    }
    Ok(())
}

pub fn check_slot(ctx: &mut Context<CheckSlot>, value: u64) -> Result<()> {
    require!(ctx.accounts.slot.value.get() == value, LabError::WrongValue);
    Ok(())
}
