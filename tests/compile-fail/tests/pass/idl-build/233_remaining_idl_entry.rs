#![allow(unexpected_cfgs)]
// A `Remaining` field is described to the IDL as one list entry.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Batch {
    pub payer: Signer,
    /// SAFETY: every account is checked by the handler.
    #[account(mut, signer, slots = 5)]
    pub rest: Remaining<UncheckedAccount>,
}

fn main() {}
