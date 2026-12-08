#![allow(unexpected_cfgs)]
// A `#[defined_type]` enum discriminant must be an integer literal, not a constant.
use naclac_lang::prelude::*;

const SECOND: u8 = 2;

#[defined_type]
#[repr(u8)]
pub enum Mode {
    A = 1,
    B = SECOND,
}

fn main() {
    let _ = SECOND;
}
