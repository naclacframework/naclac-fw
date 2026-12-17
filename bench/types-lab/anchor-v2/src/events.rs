use anchor_lang::prelude::*;

#[event(bytemuck)]
pub struct Logged {
    pub value: u64,
    pub key: Address,
}

#[event(bytemuck)]
pub struct Recorded {
    pub value: u64,
    pub key: Address,
}
