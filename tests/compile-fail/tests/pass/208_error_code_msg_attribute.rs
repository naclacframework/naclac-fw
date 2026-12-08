#![allow(unexpected_cfgs)]
// A doc comment is an `#[error_code]` variant's message.
use naclac_lang::prelude::*;

#[error_code]
pub enum Failure {
    /// Not allowed.
    A,
}

fn main() {}
