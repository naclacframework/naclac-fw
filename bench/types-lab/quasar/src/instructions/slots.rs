use {
    crate::{errors::LabError, state::Slots},
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitSlot {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, init, payer = authority, address = Slots::seeds(authority.address()))]
    pub slot: Account<Slots>,

    pub system_program: Program<SystemProgram>,
}

#[derive(Accounts)]
pub struct BumpSlot {
    pub authority: Signer,

    #[account(mut, address = Slots::seeds(authority.address()))]
    pub slot: Option<Account<Slots>>,
}

#[derive(Accounts)]
pub struct CheckSlot {
    pub authority: Signer,

    #[account(address = Slots::seeds(authority.address()))]
    pub slot: Account<Slots>,
}

pub fn init_slot(_accounts: &mut InitSlot) -> Result<(), ProgramError> {
    Ok(())
}

pub fn bump_slot(accounts: &mut BumpSlot) -> Result<(), ProgramError> {
    if let Some(slot) = accounts.slot.as_mut() {
        let value = slot.value.checked_add(1u64).ok_or(LabError::Overflow)?;
        slot.value = value;
    }
    Ok(())
}

pub fn check_slot(accounts: &mut CheckSlot, value: u64) -> Result<(), ProgramError> {
    require!(accounts.slot.value.get() == value, LabError::WrongValue);
    Ok(())
}
