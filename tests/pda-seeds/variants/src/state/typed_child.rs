use {crate::constants::SEED_TYPED_CHILD, naclac_lang::prelude::*};

#[account]
#[seeds(SEED_TYPED_CHILD, registry_bump, bump = bump)]
pub struct TypedChild {
    pub bump: u8,
    pub registry_bump: u8,
    pub value: u64,
}
