#![allow(unexpected_cfgs)]
// `close` is accepted on a program-owned type and on an unchecked account.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    #[account(mut, close = payer)]
    pub data: Account<FooData>,

    /// SAFETY: closed only; its data is never read.
    #[account(mut, close = payer)]
    pub raw: UncheckedAccount,
}

#[account]
pub struct FooData {
    pub value: u64,
}

fn main() {}
