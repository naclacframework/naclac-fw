use {crate::constants::SEED_VAULT, naclac_lang::prelude::*};

#[account]
#[seeds(SEED_VAULT, authority, bump = bump)]
pub struct VaultV1 {
    pub authority: Address,
    pub balance: u64,
    pub bump: u8,
}

/// Larger than `VaultV1`.
#[account]
#[seeds(SEED_VAULT, authority, bump = bump)]
pub struct VaultV2 {
    pub authority: Address,
    pub balance: u64,
    pub fee: u64,
    pub bump: u8,
}

/// Smaller than `VaultV2`.
#[account]
#[seeds(SEED_VAULT, authority, bump = bump)]
pub struct VaultV3 {
    pub authority: Address,
    pub balance: u64,
    pub bump: u8,
}

/// The size of `VaultV3` with its fields in another order.
#[account]
#[seeds(SEED_VAULT, authority, bump = bump)]
pub struct VaultV4 {
    pub bump: u8,
    pub balance: u64,
    pub authority: Address,
}
