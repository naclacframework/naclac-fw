use naclac_lang::prelude::*;

#[account]
#[seeds(b"counter", authority)]
pub struct Counter {
    pub count: u64,
    pub authority: Address,
}
