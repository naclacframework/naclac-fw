//! A user's deposited stake in a pool. It lives on L1 and is the only record of
//! what the user deposited; the bet holds the prediction alone.

use {crate::constants::SEED_STAKE, naclac_lang::prelude::*};

#[account]
#[seeds(SEED_STAKE, pool_pubkey, user_pubkey, bump = bump)]
pub struct Stake {
    pub user_pubkey: Address,
    pub pool_pubkey: Address,
    pub amount: u64,
    pub bump: u8,
}
