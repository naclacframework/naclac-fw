#![allow(unexpected_cfgs)]
// A key is written once, whichever style it is in.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Foo {
    /// SAFETY: only used as the mint authority; never read or deserialized.
    pub owner: UncheckedAccount,

    #[account(mint::authority = owner, mint(authority = owner))]
    pub mint: Account<Mint>,
}

fn main() {}
