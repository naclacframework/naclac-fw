#![allow(unexpected_cfgs)]
// An `#[error_code]` discriminant must be an integer literal, not a constant.
use naclac_lang::prelude::*;

const SECOND: isize = 2;

#[error_code]
pub enum Failure {
    A = 1,
    B = SECOND,
}

fn main() {
    let _ = SECOND;
}
