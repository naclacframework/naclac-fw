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
pub struct Deposit {
    #[account(mut)]
    pub depositor: Signer,

    #[account(mut)]
    pub treasury: Account<Treasury>,

    #[account(
        mut,
        seeds = [b"vault", treasury.address().as_ref()],
        bump = treasury.vault_bump
    )]
    pub vault: UncheckedAccount,

    pub system_program: Program<System>,
}

pub fn deposit(ctx: &mut Context<Deposit>, amount: u64) -> Result<()> {
    require!(amount > 0, TreasuryError::ZeroAmount);
    require!(
        Status::from_stored(ctx.accounts.treasury.status)? == Status::Active,
        TreasuryError::Paused
    );

    let cpi_accounts = Transfer {
        from: ctx.accounts.depositor.cpi_handle_mut(),
        to: ctx.accounts.vault.cpi_handle_mut(),
    };
    let cpi_ctx = CpiContext::<_, 2>::new(ctx.accounts.system_program.address(), cpi_accounts);
    system_program::transfer(cpi_ctx, amount)?;

    let treasury = &mut ctx.accounts.treasury;
    treasury.total_deposited = treasury
        .total_deposited
        .checked_add(amount)
        .ok_or(TreasuryError::Overflow)?;

    emit!(Deposited {
        depositor: *ctx.accounts.depositor.address(),
        amount,
    });
    Ok(())
}
