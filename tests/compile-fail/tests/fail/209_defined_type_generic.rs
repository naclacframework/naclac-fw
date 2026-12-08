// A `#[defined_type]` takes no generic parameters.
use naclac_lang::prelude::*;

#[defined_type]
pub struct Pair<T> {
    pub a: T,
    pub b: T,
}

fn main() {}
