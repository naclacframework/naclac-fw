use {crate::constants::SEED_TYPED_SEEDED, naclac_lang::prelude::*};

#[account]
#[seeds(SEED_TYPED_SEEDED, owner, bump = bump)]
pub struct TypedSeeded {
    pub bump: u8,
    pub owner: Address,
    pub value: u64,
}
