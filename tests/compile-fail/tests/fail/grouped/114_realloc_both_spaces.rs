#![allow(unexpected_cfgs)]
// `realloc = <expr>` and `realloc::any_of` both set the size, so a field takes one.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

#[derive(Accounts)]
#[instruction(new_space: u64)]
pub struct Foo {
    #[account(mut)]
    pub payer: Signer,

    #[account(mut, realloc(space = new_space as usize, any_of = [FooData], payer = payer))]
    pub account: Account<FooData>,

    pub system_program: Program<System>,
}

#[account]
pub struct FooData {
    pub value: u64,
}

fn main() {}
