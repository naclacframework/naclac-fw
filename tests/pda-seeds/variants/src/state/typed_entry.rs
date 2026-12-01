use {crate::constants::SEED_TYPED_ENTRY, naclac_lang::prelude::*};

#[account]
#[seeds(SEED_TYPED_ENTRY, registry, bump = bump)]
pub struct TypedEntry {
    pub bump: u8,
    pub registry: Address,
    pub value: u64,
}
