use naclac_lang::prelude::*;

#[event]
pub struct Logged {
    pub value: u64,
    pub key: Address,
}

#[event]
pub struct Recorded {
    pub value: u64,
    pub key: Address,
}
