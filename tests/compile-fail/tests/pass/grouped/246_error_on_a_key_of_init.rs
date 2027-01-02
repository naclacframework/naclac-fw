#![allow(unexpected_cfgs)]
// A key that `init` creates the account with is not checked, so its error could not be returned.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[error_code]
pub enum MyError {
    /// The account does not match.
    Mismatch,
}

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    pub mint: Account<Mint>,

    #[account(
        init_if_needed,
        payer = payer,
        seeds = [b"vault"],
        bump,
        token(
            mint = mint @ MyError::Mismatch,
            authority = payer @ MyError::Mismatch
        )
    )]
    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

fn main() {}
