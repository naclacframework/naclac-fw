#![allow(unexpected_cfgs)]
// A `Remaining` field takes `mut`, `signer`, `executable`, `rent_exempt`, `owner` and `slots`.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Batch {
    pub payer: Signer,
    /// SAFETY: every account is checked by the handler.
    #[account(mut, signer, executable, rent_exempt, owner = "11111111111111111111111111111111", slots = 10)]
    pub rest: Remaining<UncheckedAccount>,
}

fn main() {}
