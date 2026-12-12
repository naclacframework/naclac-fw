use naclac_lang::prelude::*;
use crate::state::Vault;

#[derive(Accounts)]
pub struct TouchVaults {
    #[account(mut)]
    pub first: Account<Vault>,

    #[account(mut)]
    pub rest: Remaining<Account<Vault>>,
}

pub fn touch_vaults(ctx: Context<TouchVaults>) -> Result {
    ctx.accounts.first.balance += 1;
    for vault in ctx.accounts.rest.iter() {
        let mut vault = vault?;
        vault.balance += 1;
        NaclacAccount::exit(&vault, ctx.program_id)?;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct TouchStrict {
    #[account(mut)]
    pub a: Account<Vault>,

    #[account(mut)]
    pub b: Account<Vault>,
}

pub fn touch_strict(ctx: Context<TouchStrict>) -> Result {
    ctx.accounts.a.balance += 1;
    ctx.accounts.b.balance += 1;
    Ok(())
}
