#![allow(unexpected_cfgs)]
// A `Remaining` field takes only `mut` and `slots` in `#[account(...)]`.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Batch {
    pub payer: Signer,
    /// SAFETY: every account is checked by the handler.
    #[account(mut, slots = 10)]
    pub rest: Remaining<UncheckedAccount>,
}

fn main() {}
