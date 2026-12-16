use quasar_lang::prelude::*;

#[event(discriminator = [190, 59, 58, 105, 76, 234, 21, 199])]
pub struct TreasuryCreated {
    pub admin: Address,
    pub threshold: u8,
}

#[event(discriminator = [111, 141, 26, 45, 161, 35, 100, 57])]
pub struct Deposited {
    pub depositor: Address,
    pub amount: u64,
}

#[event(discriminator = [92, 213, 189, 201, 101, 83, 111, 83])]
pub struct ProposalExecuted {
    pub id: u64,
    pub amount: u64,
    pub recipient: Address,
}
