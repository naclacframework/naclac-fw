#![allow(unexpected_cfgs)]
// The declared accounts plus `slots` must fit one instruction's 255 accounts.
use naclac_lang::prelude::*;

#[derive(Accounts)]
pub struct Batch {
    pub payer: Signer,
    /// SAFETY: every account is checked by the handler.
    #[account(slots = 254)]
    pub rest: Remaining<UncheckedAccount>,
}

fn main() {}
