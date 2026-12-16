use quasar_lang::prelude::*;

#[event(discriminator = [70, 127, 105, 102, 92, 97, 7, 173])]
pub struct EscrowCreated {
    pub maker: Address,
    pub amount_a: u64,
    pub amount_b: u64,
}

#[event(discriminator = [227, 173, 205, 57, 1, 154, 129, 42])]
pub struct EscrowExchanged {
    pub taker: Address,
    pub amount_a: u64,
    pub amount_b: u64,
}

#[event(discriminator = [98, 241, 195, 122, 213, 0, 162, 161])]
pub struct EscrowCancelled {
    pub maker: Address,
    pub amount_a: u64,
}
