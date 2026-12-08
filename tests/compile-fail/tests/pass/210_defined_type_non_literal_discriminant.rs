#![allow(unexpected_cfgs)]
// Literal `#[defined_type]` enum discriminants are valid.
use naclac_lang::prelude::*;

#[defined_type]
#[repr(u8)]
pub enum Mode {
    A = 1,
    B = 2,
}

fn main() {}
