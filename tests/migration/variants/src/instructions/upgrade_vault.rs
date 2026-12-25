use {
    crate::state::{VaultV1, VaultV2},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct UpgradeVault {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        authority = authority,
        seeds = VaultV1::seeds(authority.address()),
        bump,
        realloc::payer = authority
    )]
    pub vault: Migration<VaultV1, VaultV2>,

    pub system_program: Program<System>,
}

/// Calls `migrate` `times` times.
pub fn upgrade_vault(ctx: Context<UpgradeVault>, fee: u64, times: u8) -> Result {
    let vault = &mut ctx.accounts.vault;
    let (authority, balance) = (vault.authority, vault.balance);
    for _ in 0..times {
        let upgraded = vault.migrate(VaultV2 {
            authority,
            balance,
            fee: 0,
            bump: 0,
        })?;
        upgraded.fee = fee;
    }
    Ok(())
}
