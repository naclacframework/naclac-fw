use {
    crate::{
        errors::TreasuryError,
        events::Deposited,
        state::{Status, Treasury, VaultPda},
    },
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct Deposit {
    #[account(mut)]
    pub depositor: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,

    #[account(mut, address = VaultPda::seeds(treasury.address()))]
    pub vault: UncheckedAccount,

    pub system_program: Program<SystemProgram>,
}

pub fn deposit(accounts: &mut Deposit, amount: u64) -> Result<(), ProgramError> {
    require!(amount > 0, TreasuryError::ZeroAmount);
    require!(
        Status::from_zc(&accounts.treasury.status) == Status::Active,
        TreasuryError::Paused
    );

    accounts
        .system_program
        .transfer(&accounts.depositor, &accounts.vault, amount)
        .invoke()?;

    let treasury = &mut accounts.treasury;
    let total = treasury
        .total_deposited
        .checked_add(amount)
        .ok_or(TreasuryError::Overflow)?;
    treasury.total_deposited = total;

    emit!(Deposited {
        depositor: *accounts.depositor.address(),
        amount,
    });
    Ok(())
}
