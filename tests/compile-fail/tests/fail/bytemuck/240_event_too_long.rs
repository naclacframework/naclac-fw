// A zero-copy event is at most 3072 bytes with its discriminator.
use naclac_lang::prelude::*;

#[event]
pub struct Log {
    pub first: [u8; 2048],
    pub second: [u8; 2048],
}

fn main() {}
