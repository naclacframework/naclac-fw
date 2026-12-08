// An `#[event]` takes no generic parameters.
use naclac_lang::prelude::*;

#[event]
pub struct Logged<T> {
    pub a: T,
}

fn main() {}
