#![allow(unexpected_cfgs)]
// `executable` is accepted on an unchecked account.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    /// SAFETY: only its `executable` flag is checked; its data is never read.
    #[account(executable)]
    pub target: UncheckedAccount,
}

fn main() {}
