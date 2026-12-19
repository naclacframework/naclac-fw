use {
    crate::{
        errors::VaultError,
        events::TokenWithdrawn,
        state::{user_account::UserAccount, vault::Vault},
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
#[instruction(vault_id: u64)]
pub struct Withdraw {
    #[account(mut)]
    pub payer: Signer,

    #[account(mint::token_program = token_program)]
    pub mint: InterfaceAccount<Mint>,

    #[account(
        seeds = Vault::seeds(vault_id),
        bump
    )]
    pub vault_account: Account<Vault>,

    #[account(
        mut,
        token::mint = mint,
        token::authority = vault_account,
        token::token_program = token_program,
    )]
    pub vault_token_account: InterfaceAccount<TokenAccount>,

    #[account(
        mut,
        token::mint = mint,
        token::token_program = token_program,
    )]
    pub user_token_account: InterfaceAccount<TokenAccount>,

    #[account(
        mut,
        seeds = UserAccount::seeds(vault_id, payer.address(), mint.address()),
        bump
    )]
    pub user_account: Account<UserAccount>,

    pub token_program: Interface<TokenInterface>,
}

pub fn withdraw(ctx: Context<Withdraw>, _vault_id: u64, amount: u64) -> Result {
    require!(amount > 0, VaultError::ZeroAmount);

    let user = &mut ctx.accounts.user_account;
    require!(user.balance >= amount, VaultError::InsufficientFunds);
    user.balance -= amount;

    let decimals = ctx.accounts.mint.decimals();

    ctx.accounts.vault_account.with_signer_seeds(|signer_seeds| {
        ctx.accounts.token_program.transfer_checked_signed(
            TransferCheckedAccounts {
                from: &mut ctx.accounts.vault_token_account,
                mint: &ctx.accounts.mint,
                to: &mut ctx.accounts.user_token_account,
                authority: &ctx.accounts.vault_account,
            },
            amount,
            decimals,
            signer_seeds,
        )
    })?;

    emit!(TokenWithdrawn {
        user: ctx.accounts.payer.address(),
        amount,
        total_vault_balance: ctx.accounts.vault_token_account.amount() - amount,
    });

    Ok(())
}
