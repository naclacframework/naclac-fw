#![allow(unexpected_cfgs)]
// A `mut` account is taken where a step writes and where it only reads.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub owner: Signer,

    #[account(mut)]
    pub vault: Account<TokenAccount>,

    pub token_program: Program<Token>,
}

pub fn close(accounts: &mut Foo) -> Result {
    let cpi = accounts.cpi_handles();
    cpi.token_program.batch((
        RevokeStep {
            source: &cpi.vault,
            authority: &cpi.owner,
        },
        CloseAccountStep {
            account: &cpi.vault,
            destination: &cpi.owner,
            authority: &cpi.owner,
        },
    ))
}

fn main() {}
