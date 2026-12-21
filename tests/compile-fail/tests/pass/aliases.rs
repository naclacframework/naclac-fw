#![allow(unexpected_cfgs)]
// Type aliases behave like the types they name, without the macros reading
// the crate's source: a documented alias of `UncheckedAccount` is accepted and
// an alias of `Account<T>` keeps its checks.
use naclac_lang::prelude::*;

declare_id!("6queAeH2Cq6WPuq6tpgRFBtFBanSNW3zdc9Y8dm4g7oF");

#[account]
pub struct Foo {
    pub value: u64,
}

type Raw = UncheckedAccount;
type Pool = Account<Foo>;

#[derive(Accounts)]
pub struct Touch {
    /// SAFETY: test fixture; only the address is read.
    pub raw: Raw,
    #[account(mut)]
    pub pool: Pool,
    #[account(seeds = [b"pool", &[1u8]])]
    pub seeded: Pool,
}

fn main() {}
