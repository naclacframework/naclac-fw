use quasar_lang::prelude::*;

#[account(discriminator = [255, 176, 4, 245, 188, 253, 124, 25], set_inner)]
#[seeds(b"counter", authority: Address)]
pub struct Counter {
    pub count: u64,
    pub authority: Address,
}
