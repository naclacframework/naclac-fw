#![allow(unexpected_cfgs)]
// `close` on a type owned by another program can never pass.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    #[account(mut, close = payer)]
    pub mint: Account<Mint>,
}

fn main() {}
