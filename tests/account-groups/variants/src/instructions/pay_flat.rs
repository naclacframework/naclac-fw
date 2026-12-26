use {
    crate::state::{Receipt, Vault},
    naclac_lang::prelude::*,
};

/// The accounts of `PayGrouped`, written by hand.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct PayFlat {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        authority = authority,
        seeds = Vault::seeds(authority.address(), id),
        bump
    )]
    pub vault: Account<Vault>,

    #[account(mut)]
    pub receiver: SystemAccount,

    pub system_program: Program<System>,

    #[account(
        init_if_needed,
        payer = authority,
        seeds = Receipt::seeds(vault.address()),
        bump
    )]
    pub receipt: Account<Receipt>,
}

pub fn pay_flat(ctx: Context<PayFlat>, _id: u64, amount: u64) -> Result {
    if ctx.bumps.vault != ctx.accounts.vault.bump {
        return Err(ProgramError::InvalidSeeds);
    }
    ctx.accounts.system_program.transfer(
        SystemTransferAccounts {
            from: &mut ctx.accounts.authority,
            to: &mut ctx.accounts.receiver,
        },
        amount,
    )?;
    let balance = ctx.accounts.vault.balance;
    ctx.accounts.vault.balance = balance
        .checked_sub(amount)
        .ok_or(ProgramError::InsufficientFunds)?;
    let vault = ctx.accounts.vault.address();
    let total = ctx.accounts.receipt.total;
    ctx.accounts.receipt.vault = vault;
    ctx.accounts.receipt.total = total + amount;
    Ok(())
}
