use anchor_lang::prelude::*;

#[account]
pub struct EscrowState {
    pub maker: Address,
    pub mint_a: Address,
    pub mint_b: Address,
    pub amount_a: PodU64,
    pub amount_b: PodU64,
    pub bump: u8,
}
