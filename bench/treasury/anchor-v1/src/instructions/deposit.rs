use {
    crate::{
        errors::TreasuryError,
        events::Deposited,
        state::{Status, Treasury},
    },
    anchor_lang::{
        prelude::*,
        system_program::{self, Transfer},
    },
};

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub depositor: Signer<'info>,

    #[account(mut)]
    pub treasury: Account<'info, Treasury>,

    /// CHECK: a lamport-only PDA with no data, checked by `seeds` against the stored vault bump.
    #[account(
        mut,
        seeds = [b"vault", treasury.key().as_ref()],
        bump = treasury.vault_bump
    )]
    pub vault: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
    require!(amount > 0, TreasuryError::ZeroAmount);
    require!(
        ctx.accounts.treasury.status == Status::Active,
        TreasuryError::Paused
    );

    system_program::transfer(
        CpiContext::new(
            ctx.accounts.system_program.key(),
            Transfer {
                from: ctx.accounts.depositor.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
            },
        ),
        amount,
    )?;

    let treasury = &mut ctx.accounts.treasury;
    treasury.total_deposited = treasury
        .total_deposited
        .checked_add(amount)
        .ok_or(TreasuryError::Overflow)?;

    emit!(Deposited {
        depositor: ctx.accounts.depositor.key(),
        amount,
    });
    Ok(())
}
