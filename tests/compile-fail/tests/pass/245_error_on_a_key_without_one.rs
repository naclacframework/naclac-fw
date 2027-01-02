#![allow(unexpected_cfgs)]
// A key takes `@ Error` only when its check can tell that it was this key that failed.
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
        associated_token::mint = mint @ MyError::Mismatch,
        associated_token::authority = payer @ MyError::Mismatch,
        associated_token::bump = 255
    )]
    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

fn main() {}
