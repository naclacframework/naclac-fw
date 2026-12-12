use naclac_lang::prelude::*;
use crate::state::Vault;

#[derive(Accounts)]
pub struct CheckSignerRule {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: never read; only its flags matter.
    #[account(signer)]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn check_signer_rule(ctx: Context<CheckSignerRule>) -> Result {
    ctx.accounts.first.balance += 1;
    Ok(())
}

#[derive(Accounts)]
pub struct CheckExecutableRule {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: never read; only its flags matter.
    #[account(executable)]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn check_executable_rule(ctx: Context<CheckExecutableRule>) -> Result {
    ctx.accounts.first.balance += 1;
    Ok(())
}

#[derive(Accounts)]
pub struct CheckOwnerRentRules {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: never read; only its owner and lamports matter.
    #[account(rent_exempt, owner = "11111111111111111111111111111111")]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn check_owner_rent_rules(ctx: Context<CheckOwnerRentRules>) -> Result {
    ctx.accounts.first.balance += 1;
    Ok(())
}
