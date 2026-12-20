use {crate::state::MintAuthority, naclac_lang::prelude::*};

#[derive(Accounts)]
pub struct CheckRemainingVaults {
    pub mint: Account<Mint>,
    pub mint_authority: Account<MintAuthority>,

    #[account(token::mint = mint, token::authority = mint_authority)]
    pub vaults: Remaining<Account<TokenAccount>>,
}

pub fn check_remaining_vaults(ctx: Context<CheckRemainingVaults>) -> Result {
    for vault in ctx.accounts.vaults.iter() {
        vault?;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct CheckRemainingVaultsUnchecked {
    pub mint: Account<Mint>,
    pub mint_authority: Account<MintAuthority>,

    /// SAFETY: each item is checked by the `token::` constraints below, which
    /// also require it to be owned by the Token or Token-2022 program.
    #[account(token::mint = mint, token::authority = mint_authority)]
    pub vaults: Remaining<UncheckedAccount>,
}

pub fn check_remaining_vaults_unchecked(ctx: Context<CheckRemainingVaultsUnchecked>) -> Result {
    for vault in ctx.accounts.vaults.iter() {
        vault?;
    }
    Ok(())
}
