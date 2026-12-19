use {crate::constants::SEED_USER_ACCOUNT, naclac_lang::prelude::*};

#[account]
#[seeds(SEED_USER_ACCOUNT, vault_id, owner, mint, bump = bump)]
pub struct UserAccount {
    pub vault_id: u64,
    pub owner: Address,
    pub mint: Address,
    pub balance: u64,
    pub bump: u8,
}
