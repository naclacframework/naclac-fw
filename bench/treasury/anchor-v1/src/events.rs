use anchor_lang::prelude::*;

#[event]
pub struct TreasuryCreated {
    pub admin: Pubkey,
    pub threshold: u8,
}

#[event]
pub struct Deposited {
    pub depositor: Pubkey,
    pub amount: u64,
}

#[event]
pub struct ProposalExecuted {
    pub id: u64,
    pub amount: u64,
    pub recipient: Pubkey,
}
