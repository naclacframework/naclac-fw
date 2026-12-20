#![allow(unexpected_cfgs)]
// A `Remaining` field rejects a key it does not support, such as `seeds`.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Batch {
    pub payer: Signer,
    /// SAFETY: every account is checked by the handler.
    #[account(seeds = [b"batch"])]
    pub rest: Remaining<UncheckedAccount>,
}

fn main() {}
