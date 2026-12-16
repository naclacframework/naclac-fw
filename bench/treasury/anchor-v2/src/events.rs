use anchor_lang::prelude::*;

#[event(bytemuck)]
pub struct TreasuryCreated {
    pub admin: Address,
    pub threshold: u8,
}

#[event(bytemuck)]
pub struct Deposited {
    pub depositor: Address,
    pub amount: u64,
}

#[event(bytemuck)]
pub struct ProposalExecuted {
    pub id: u64,
    pub amount: u64,
    pub recipient: Address,
}
