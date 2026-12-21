#![allow(unexpected_cfgs)]
// `executable` on a `Program` field repeats a check its type already makes.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
pub struct Foo {
    #[account(executable)]
    pub system_program: Program<System>,
}

fn main() {}
