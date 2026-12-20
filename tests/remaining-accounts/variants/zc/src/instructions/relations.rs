use {crate::state::Vault, naclac_lang::prelude::*};

#[derive(Accounts)]
pub struct CheckVaultAuthority {
    pub authority: Signer,

    #[account(authority = authority)]
    pub vaults: Remaining<Account<Vault>>,
}

pub fn check_vault_authority(ctx: Context<CheckVaultAuthority>) -> Result {
    for vault in ctx.accounts.vaults.iter() {
        vault?;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct CheckFirstVaultAuthority {
    pub authority: Signer,

    #[account(authority = authority)]
    pub vaults: Remaining<Account<Vault>>,
}

pub fn check_first_vault_authority(ctx: Context<CheckFirstVaultAuthority>) -> Result {
    if let Some(vault) = ctx.accounts.vaults.get(0) {
        vault?;
    }
    Ok(())
}
