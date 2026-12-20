use naclac_lang::prelude::*;
use crate::state::Vault;
use crate::constants::{SEED_VAULT_A, SEED_VAULT_B};

#[derive(Accounts)]
pub struct InitVaultA {
    #[account(mut)]
    pub payer: Signer,

    #[account(init, payer = payer, seeds = [SEED_VAULT_A])]
    pub vault_a: Account<Vault>,

    pub system_program: Program<System>,
}

pub fn init_vault_a(ctx: Context<InitVaultA>) -> Result {
    ctx.accounts.vault_a.balance = 0;
    ctx.accounts.vault_a.authority = ctx.accounts.payer.address();
    Ok(())
}

#[derive(Accounts)]
pub struct InitVaultB {
    #[account(mut)]
    pub payer: Signer,

    #[account(init, payer = payer, seeds = [SEED_VAULT_B])]
    pub vault_b: Account<Vault>,

    pub system_program: Program<System>,
}

pub fn init_vault_b(ctx: Context<InitVaultB>) -> Result {
    ctx.accounts.vault_b.balance = 0;
    Ok(())
}
