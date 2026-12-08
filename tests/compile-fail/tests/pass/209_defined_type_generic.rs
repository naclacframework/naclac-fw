// One concrete type per use is valid.
use naclac_lang::prelude::*;

#[defined_type]
pub struct PairU64 {
    pub a: u64,
    pub b: u64,
}

fn main() {}
