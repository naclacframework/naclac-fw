use naclac_lang::prelude::*;
use crate::errors::TestError;

#[derive(Accounts)]
pub struct CheckCustomConstraint {
    /// SAFETY: only its address is checked.
    #[account(address = SYSTEM_PROGRAM_ID @ TestError::Unauthorized)]
    pub target: UncheckedAccount,

    /// SAFETY: only its owner is checked.
    #[account(owner = SYSTEM_PROGRAM_ID @ TestError::TooLarge)]
    pub owned: UncheckedAccount,

    /// SAFETY: only the owner of each account is checked.
    #[account(owner = SYSTEM_PROGRAM_ID @ TestError::ZeroAmount)]
    pub rest: Remaining<UncheckedAccount>,
}

pub fn check_custom_constraint(_ctx: Context<CheckCustomConstraint>) -> Result {
    Ok(())
}
