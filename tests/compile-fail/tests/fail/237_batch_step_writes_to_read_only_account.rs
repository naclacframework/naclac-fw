#![allow(unexpected_cfgs)]
// A batch step writes only to an account declared `mut`.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    pub owner: Signer,

    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
}

pub fn revoke(accounts: &mut Foo) -> Result {
    let cpi = accounts.cpi_handles();
    cpi.token_program.batch(RevokeStep {
        source: &cpi.vault,
        authority: &cpi.owner,
    })
}

fn main() {}
