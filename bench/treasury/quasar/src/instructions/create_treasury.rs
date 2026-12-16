use {
    crate::{
        errors::TreasuryError,
        events::TreasuryCreated,
        state::{Status, Treasury, VaultPda, MAX_MEMBERS},
    },
    quasar_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CreateTreasury {
    #[account(mut)]
    pub admin: Signer,

    #[account(mut, init, payer = admin, address = Treasury::seeds(admin.address()))]
    pub treasury: Account<Treasury>,

    #[account(address = VaultPda::seeds(treasury.address()))]
    pub vault: UncheckedAccount,

    pub system_program: Program<SystemProgram>,
}

pub fn create_treasury(
    accounts: &mut CreateTreasury,
    bumps: &CreateTreasuryBumps,
    vault_bump: u8,
    threshold: u8,
) -> Result<(), ProgramError> {
    require!(bumps.vault == vault_bump, ProgramError::InvalidSeeds);
    require!(
        threshold > 0 && usize::from(threshold) <= MAX_MEMBERS,
        TreasuryError::InvalidThreshold
    );

    accounts.treasury.admin = *accounts.admin.address();
    accounts.treasury.bump = bumps.treasury;
    accounts.treasury.vault_bump = vault_bump;
    accounts.treasury.threshold = threshold;
    accounts.treasury.status = Status::Active.to_zc();

    emit!(TreasuryCreated {
        admin: *accounts.admin.address(),
        threshold,
    });
    Ok(())
}
