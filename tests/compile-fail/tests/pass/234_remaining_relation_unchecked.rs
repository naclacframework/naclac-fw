#![allow(unexpected_cfgs)]
// A relation reads each item's data, so a `Remaining` list with one is typed.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[account]
pub struct Bet {
    pub authority: Address,
}

#[derive(Accounts)]
pub struct Batch {
    pub owner: Signer,
    #[account(authority = owner)]
    pub rest: Remaining<Account<Bet>>,
}

#[derive(Accounts)]
pub struct Vaults {
    pub mint: Account<Mint>,
    pub authority: Signer,
    pub token_program: Program<Token>,
    #[account(
        token::mint = mint,
        token::authority = authority,
        token::token_program = token_program
    )]
    pub vaults: Remaining<Account<TokenAccount>>,
}

#[derive(Accounts)]
pub struct Mints {
    pub authority: Signer,
    /// SAFETY: each item's data is checked by `mint::`.
    #[account(mint::decimals = 6, mint::authority = authority)]
    pub mints: Remaining<UncheckedAccount>,
}

fn main() {}
