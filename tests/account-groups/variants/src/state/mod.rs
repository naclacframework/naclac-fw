use {
    crate::constants::{SEED_RECEIPT, SEED_VAULT},
    naclac_lang::prelude::*,
};

#[account]
#[seeds(SEED_VAULT, authority, id, bump = bump)]
pub struct Vault {
    pub authority: Address,
    pub id: u64,
    pub balance: u64,
    pub bump: u8,
}

#[account]
#[seeds(SEED_RECEIPT, vault, bump = bump)]
pub struct Receipt {
    pub vault: Address,
    pub total: u64,
    pub bump: u8,
}
