#![allow(unexpected_cfgs)]
// A `Remaining` field comes after every declared account.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Batch {
    /// SAFETY: every account is checked by the handler.
    pub rest: Remaining<UncheckedAccount>,
    pub payer: Signer,
}

fn main() {}
