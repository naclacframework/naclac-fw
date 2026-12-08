// An `#[account]` takes no generic parameters.
use naclac_lang::prelude::*;

#[account]
pub struct Pair<T> {
    pub a: T,
}

fn main() {}
