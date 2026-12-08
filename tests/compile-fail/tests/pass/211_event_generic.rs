// One concrete event type per use is valid.
use naclac_lang::prelude::*;

#[event]
pub struct LoggedU64 {
    pub a: u64,
}

fn main() {}
