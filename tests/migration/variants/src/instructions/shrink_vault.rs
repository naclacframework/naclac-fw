use {
    crate::state::{VaultV2, VaultV3},
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct ShrinkVault {
    #[account(mut)]
    pub authority: Signer,

    #[account(
        mut,
        seeds = VaultV2::seeds(authority.address()),
        bump,
        realloc::payer = authority
    )]
    pub vault: Box<Migration<VaultV2, VaultV3>>,

    /// SAFETY: only receives lamports.
    #[account(mut)]
    pub receiver: UncheckedAccount,

    pub system_program: Program<System>,
}

/// Makes a CPI after migrating that is given the authority and not the vault.
pub fn shrink_vault(ctx: Context<ShrinkVault>) -> Result {
    let vault = &mut ctx.accounts.vault;
    let (authority, balance) = (vault.authority, vault.balance);
    vault.migrate(VaultV3 {
        authority,
        balance,
        bump: 0,
    })?;
    ctx.accounts.system_program.transfer(
        SystemTransferAccounts {
            from: &mut ctx.accounts.authority,
            to: &mut ctx.accounts.receiver,
        },
        1_000_000,
    )?;
    Ok(())
}
