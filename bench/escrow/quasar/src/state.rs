use quasar_lang::prelude::*;

#[account(discriminator = [19, 90, 148, 111, 55, 130, 229, 108], set_inner)]
#[seeds(b"escrow", maker: Address, id: u64)]
pub struct EscrowState {
    pub maker: Address,
    pub mint_a: Address,
    pub mint_b: Address,
    pub amount_a: u64,
    pub amount_b: u64,
    pub bump: u8,
}
