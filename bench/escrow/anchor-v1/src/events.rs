use anchor_lang::prelude::*;

#[event]
pub struct EscrowCreated {
    pub maker: Pubkey,
    pub amount_a: u64,
    pub amount_b: u64,
}

#[event]
pub struct EscrowExchanged {
    pub taker: Pubkey,
    pub amount_a: u64,
    pub amount_b: u64,
}

#[event]
pub struct EscrowCancelled {
    pub maker: Pubkey,
    pub amount_a: u64,
}
