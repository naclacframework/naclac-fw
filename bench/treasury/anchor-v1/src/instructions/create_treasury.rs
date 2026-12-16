use {
    crate::{
        errors::TreasuryError,
        events::TreasuryCreated,
        state::{Status, Treasury, MAX_MEMBERS},
    },
    anchor_lang::prelude::*,
};

#[derive(Accounts)]
pub struct CreateTreasury<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(
        init,
        payer = admin,
        space = 8 + Treasury::INIT_SPACE,
        seeds = [b"treasury", admin.key().as_ref()],
        bump
    )]
    pub treasury: Account<'info, Treasury>,

    /// CHECK: a lamport-only PDA with no data, checked by `seeds` at its canonical bump.
    #[account(seeds = [b"vault", treasury.key().as_ref()], bump)]
    pub vault: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

pub fn create_treasury(
    ctx: Context<CreateTreasury>,
    vault_bump: u8,
    threshold: u8,
) -> Result<()> {
    if ctx.bumps.vault != vault_bump {
        return Err(anchor_lang::error::ErrorCode::ConstraintSeeds.into());
    }
    require!(
        threshold > 0 && usize::from(threshold) <= MAX_MEMBERS,
        TreasuryError::InvalidThreshold
    );

    let treasury = &mut ctx.accounts.treasury;
    treasury.admin = ctx.accounts.admin.key();
    treasury.bump = ctx.bumps.treasury;
    treasury.vault_bump = vault_bump;
    treasury.threshold = threshold;
    treasury.status = Status::Active;

    emit!(TreasuryCreated {
        admin: ctx.accounts.admin.key(),
        threshold,
    });
    Ok(())
}
