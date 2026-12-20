#![allow(unexpected_cfgs)]
// A relation reads each item's data, so a `Remaining` list with one is typed.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Batch {
    pub owner: Signer,
    /// SAFETY: every account is checked by the handler.
    #[account(authority = owner)]
    pub rest: Remaining<UncheckedAccount>,
}

fn main() {}
