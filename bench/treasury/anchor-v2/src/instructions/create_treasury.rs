use {
    crate::{
        errors::TreasuryError,
        events::TreasuryCreated,
        state::{Status, Treasury, MAX_MEMBERS},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CreateTreasury {
    #[account(mut)]
    pub admin: Signer,

    #[account(
        init,
        payer = admin,
        seeds = [b"treasury", admin.address().as_ref()],
        bump
    )]
    pub treasury: Account<Treasury>,

    #[account(seeds = [b"vault", treasury.address().as_ref()], bump)]
    pub vault: UncheckedAccount,

    pub system_program: Program<System>,
}

pub fn create_treasury(
    ctx: &mut Context<CreateTreasury>,
    vault_bump: u8,
    threshold: u8,
) -> Result<()> {
    if ctx.bumps.vault != vault_bump {
        return Err(ErrorCode::ConstraintSeeds.into());
    }
    require!(
        threshold > 0 && usize::from(threshold) <= MAX_MEMBERS,
        TreasuryError::InvalidThreshold
    );

    let treasury = &mut ctx.accounts.treasury;
    treasury.admin = *ctx.accounts.admin.address();
    treasury.bump = ctx.bumps.treasury;
    treasury.vault_bump = vault_bump;
    treasury.threshold = threshold;
    treasury.status = Status::Active as u8;

    emit!(TreasuryCreated {
        admin: *ctx.accounts.admin.address(),
        threshold,
    });
    Ok(())
}
