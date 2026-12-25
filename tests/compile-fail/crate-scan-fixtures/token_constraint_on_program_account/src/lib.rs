//! Must FAIL to build: `token::` and `mint::` on a program's own account would read its data as
//! a token account or a mint. Checked by `tests/diagnostics.rs`.
use naclac_lang::prelude::*;

declare_id!("6queAeH2Cq6WPuq6tpgRFBtFBanSNW3zdc9Y8dm4g7oF");

#[account]
pub struct Vault {
    pub amount: u64,
}

#[derive(Accounts)]
pub struct ReadProgramAccountAsTokens {
    pub authority: Signer,
    pub mint: Account<Mint>,

    #[account(token::mint = mint, token::authority = authority)]
    pub vault: Account<Vault>,

    #[account(mint::decimals = 6, mint::authority = authority)]
    pub other: Account<Vault>,
}
