use {
    crate::{
        errors::VaultError,
        events::TokenWithdrawn,
        groups::VaultTransfer,
        state::{user_account::UserAccount, vault::Vault},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(vault_id: u64)]
pub struct Withdraw {
    #[account(group)]
    pub transfer: VaultTransfer,

    #[account(
        mut,
        seeds = UserAccount::seeds(vault_id, transfer.payer.address(), transfer.mint.address()),
        bump
    )]
    pub user_account: Account<UserAccount>,
}

pub fn withdraw(ctx: Context<Withdraw>, _vault_id: u64, amount: u64) -> Result {
    require!(amount > 0, VaultError::ZeroAmount);

    let user = &mut ctx.accounts.user_account;
    require!(user.balance >= amount, VaultError::InsufficientFunds);
    user.balance -= amount;

    let transfer = &mut ctx.accounts.transfer;
    transfer.pay_user(amount)?;

    emit!(TokenWithdrawn {
        user: transfer.payer.address(),
        amount,
        total_vault_balance: transfer.vault_token_account.amount(),
    });

    Ok(())
}
