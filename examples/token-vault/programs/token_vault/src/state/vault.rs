use {crate::constants::SEED_VAULT, naclac_lang::prelude::*};

#[account]
#[seeds(SEED_VAULT, vault_id, bump = bump)]
pub struct Vault {
    pub vault_id: u64,
    pub bump: u8,
}
