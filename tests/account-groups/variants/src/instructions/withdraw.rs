use {
    crate::{groups::VaultAccess, state::Vault},
    naclac_lang::prelude::*,
};

/// Names its group by path and has no account of its own.
#[derive(Accounts)]
#[instruction(id: u64)]
pub struct WithdrawGrouped {
    #[account(group)]
    pub access: crate::groups::VaultAccess,
}

pub fn withdraw_grouped(ctx: Context<WithdrawGrouped>, _id: u64, amount: u64) -> Result {
    ctx.accounts.access.withdraw(amount)
}

/// Uses the group's struct as the accounts of an instruction.
pub fn withdraw_direct(ctx: Context<VaultAccess>, _id: u64, amount: u64) -> Result {
    ctx.accounts.withdraw(amount)
}
