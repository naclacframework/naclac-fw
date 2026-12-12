use naclac_lang::prelude::*;
use crate::state::Vault;

#[derive(Accounts)]
pub struct CheckRemainingRules {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: never read; only its flags and owner matter.
    #[account(signer, owner = "11111111111111111111111111111111")]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn check_remaining_rules(ctx: Context<CheckRemainingRules>) -> Result {
    ctx.accounts.first.balance += 1;
    Ok(())
}
