#![allow(unexpected_cfgs)]
// `token::` sets the size of the account it creates, so `space` is never read.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    pub mint: Account<Mint>,

    #[account(init, payer = payer, space = 200, token::mint = mint, token::authority = payer)]
    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

fn main() {}
