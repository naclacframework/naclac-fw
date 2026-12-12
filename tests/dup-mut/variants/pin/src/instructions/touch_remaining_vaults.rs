use naclac_lang::prelude::*;
use crate::state::Vault;

#[derive(Accounts)]
pub struct TouchRemainingVaults {
    #[account(mut)]
    pub first: Account<Vault>,

    #[account(mut)]
    pub rest: Remaining<Account<Vault>>,
}

pub fn touch_remaining_vaults(ctx: Context<TouchRemainingVaults>) -> Result {
    ctx.accounts.first.balance += 1;
    for vault in ctx.accounts.rest.iter() {
        let mut vault = vault?;
        vault.balance += 1;
        NaclacAccount::exit(&vault, ctx.program_id)?;
    }
    Ok(())
}
