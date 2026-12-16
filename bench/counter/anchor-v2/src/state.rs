use anchor_lang::prelude::*;

#[account]
pub struct Counter {
    pub count: PodU64,
    pub authority: Address,
}
