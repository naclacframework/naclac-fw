#![allow(unexpected_cfgs)]
// A field that creates a mint names its decimals and its authority.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    /// SAFETY: created by `init`.
    #[account(init, payer = payer, seeds = [b"mint"], bump, mint::decimals = 6, mint::authority = payer)]
    pub mint: UncheckedAccount,

    pub token_program: Program<Token>,
    pub system_program: Program<System>,
}

fn main() {}
