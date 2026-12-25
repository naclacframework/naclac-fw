use {
    crate::state::{VaultV1, VaultV2},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct UpgradeOptional {
    #[account(mut)]
    pub authority: Signer,

    #[account(mut, authority = authority, realloc::payer = authority)]
    pub vault: Option<Migration<VaultV1, VaultV2>>,

    pub system_program: Program<System>,
}

pub fn upgrade_optional(ctx: Context<UpgradeOptional>, fee: u64) -> Result {
    if let Some(vault) = ctx.accounts.vault.as_mut() {
        let (authority, balance, bump) = (vault.authority, vault.balance, vault.bump);
        vault.migrate(VaultV2 {
            authority,
            balance,
            fee,
            bump,
        })?;
    }
    Ok(())
}
