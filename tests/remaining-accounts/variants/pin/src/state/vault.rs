use naclac_lang::prelude::*;

#[account]
pub struct Vault {
    pub balance: u64,
    pub authority: Address,
}
