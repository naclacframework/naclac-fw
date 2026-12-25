use {
    crate::state::{VaultV3, VaultV4},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct ReorderVault {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        seeds = VaultV3::seeds(authority.address()),
        bump,
        realloc::payer = authority
    )]
    pub vault: Migration<VaultV3, VaultV4>,

    pub system_program: Program<System>,
}

pub fn reorder_vault(ctx: Context<ReorderVault>) -> Result {
    let vault = &mut ctx.accounts.vault;
    let (authority, balance) = (vault.authority, vault.balance);
    vault.migrate(VaultV4 {
        bump: 0,
        balance,
        authority,
    })?;
    Ok(())
}
