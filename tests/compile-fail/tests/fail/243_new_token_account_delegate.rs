#![allow(unexpected_cfgs)]
// `delegate` checks an account that exists, so it is not for one that `init` creates.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    pub mint: Account<Mint>,

    #[account(init, payer = payer, seeds = [b"vault"], bump, token::mint = mint, token::authority = payer, token::delegate = None)]
    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

fn main() {}
