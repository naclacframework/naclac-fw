use naclac_lang::prelude::*;

/// A wallet, and a PDA that only holds lamports.
#[derive(Accounts)]
pub struct CheckSystemAccount {
    pub wallet: SystemAccount,

    #[account(seeds = [b"sol_vault", wallet.address().as_ref()], bump)]
    pub sol_vault: SystemAccount,
}

pub fn check_system_account(_ctx: Context<CheckSystemAccount>) -> Result {
    Ok(())
}
