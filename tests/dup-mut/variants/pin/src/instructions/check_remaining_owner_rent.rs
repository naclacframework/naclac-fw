use naclac_lang::prelude::*;
use crate::state::Vault;

#[derive(Accounts)]
pub struct CheckRemainingOwnerRent {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: never read; only its owner and lamports matter.
    #[account(rent_exempt, owner = "11111111111111111111111111111111")]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn check_remaining_owner_rent(ctx: Context<CheckRemainingOwnerRent>) -> Result {
    ctx.accounts.first.balance += 1;
    Ok(())
}
