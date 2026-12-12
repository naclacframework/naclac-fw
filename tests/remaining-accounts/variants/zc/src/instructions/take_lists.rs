use naclac_lang::prelude::*;
use crate::state::Vault;

#[derive(Accounts)]
pub struct TakeDefault {
    #[account(mut)]
    pub a: Account<Vault>,

    #[account(mut)]
    pub b: Account<Vault>,

    /// SAFETY: never read; only how many there are matters.
    pub rest: Remaining<UncheckedAccount>,
}

pub fn take_default(ctx: Context<TakeDefault>) -> Result {
    ctx.accounts.a.balance += 1;
    ctx.accounts.b.balance += 1;
    Ok(())
}

#[derive(Accounts)]
pub struct TakeSlots {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: never read; only how many there are matters.
    #[account(slots = 5)]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn take_slots(ctx: Context<TakeSlots>) -> Result {
    ctx.accounts.first.balance += 1;
    Ok(())
}

#[derive(Accounts)]
pub struct TakeMax {
    #[account(mut)]
    pub first: Account<Vault>,

    /// SAFETY: never read; only how many there are matters.
    #[account(slots = 254)]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn take_max(ctx: Context<TakeMax>) -> Result {
    ctx.accounts.first.balance += 1;
    Ok(())
}
