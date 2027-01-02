#![allow(unexpected_cfgs)]
// A new mint is created with an authority; `None` checks an existing one.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    #[account(init, payer = payer, seeds = [b"mint"], bump, mint::decimals = 6, mint::authority = payer, mint::freeze_authority = None)]
    pub mint: Account<Mint>,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

fn main() {}
