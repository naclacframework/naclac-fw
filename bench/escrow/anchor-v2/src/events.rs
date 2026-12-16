use anchor_lang::prelude::*;

#[event(bytemuck)]
pub struct EscrowCreated {
    pub maker: Address,
    pub amount_a: u64,
    pub amount_b: u64,
}

#[event(bytemuck)]
pub struct EscrowExchanged {
    pub taker: Address,
    pub amount_a: u64,
    pub amount_b: u64,
}

#[event(bytemuck)]
pub struct EscrowCancelled {
    pub maker: Address,
    pub amount_a: u64,
}
