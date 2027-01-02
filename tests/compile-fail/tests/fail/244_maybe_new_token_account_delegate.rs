#![allow(unexpected_cfgs)]
// A new token account has no delegate, so one that may be new can only be required to have none.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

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
        token::mint = mint,
        token::authority = payer,
        token::delegate = payer
    )]
    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

fn main() {}
