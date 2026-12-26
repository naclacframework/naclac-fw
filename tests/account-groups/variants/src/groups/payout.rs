use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Payout {
    #[account(mut)]
    pub receiver: SystemAccount,

    pub system_program: Program<System>,
}
