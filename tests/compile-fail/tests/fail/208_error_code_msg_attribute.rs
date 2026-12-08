#![allow(unexpected_cfgs)]
// An `#[error_code]` variant's message is its doc comment, not `#[msg(..)]`.
use naclac_lang::prelude::*;

#[error_code]
pub enum Failure {
    #[msg("Not allowed.")]
    A,
}

fn main() {}
