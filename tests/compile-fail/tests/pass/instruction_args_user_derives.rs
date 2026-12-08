// Valid: `#[instruction_args]` keeps a `Clone`/`Copy` derive the user wrote and
// adds only the ones that are missing.
use naclac_lang::prelude::*;

#[instruction_args]
#[derive(Clone, Copy)]
pub struct Fixed {
    pub amount: u64,
}

#[instruction_args]
#[derive(Clone)]
pub struct Dynamic {
    pub amount: u64,
    #[allow_heap]
    pub memo: Vec<u8>,
}

fn main() {}
