#![allow(unexpected_cfgs)]
// A created token account is either at an address of this program or an associated one.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub owner: Signer,

    pub mint: Account<Mint>,

    #[account(init, payer = owner, token::mint = mint, token::authority = owner, associated_token::mint = mint, associated_token::authority = owner)]
    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
    pub associated_token_program: Program<AssociatedToken>,
    pub system_program: Program<System>,
}

fn main() {}
