#![allow(unexpected_cfgs)]
// Literal `#[error_code]` discriminants are valid.
use naclac_lang::prelude::*;

#[error_code]
pub enum Failure {
    A = 1,
    B = 2,
}

fn main() {}
