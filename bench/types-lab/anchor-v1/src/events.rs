use anchor_lang::prelude::*;

#[event]
pub struct Logged {
    pub value: u64,
    pub key: Pubkey,
}

#[event]
pub struct Recorded {
    pub value: u64,
    pub key: Pubkey,
}
