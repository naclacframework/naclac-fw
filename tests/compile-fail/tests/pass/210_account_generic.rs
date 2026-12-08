// One concrete account type per use is valid.
use naclac_lang::prelude::*;

#[account]
pub struct PairU64 {
    pub a: u64,
}

fn main() {}
