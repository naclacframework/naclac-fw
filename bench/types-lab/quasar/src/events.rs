use quasar_lang::prelude::*;

#[event(discriminator = [178, 139, 3, 127, 62, 125, 118, 199])]
pub struct Logged {
    pub value: u64,
    pub key: Address,
}

#[event(discriminator = [76, 36, 39, 188, 150, 68, 24, 241])]
pub struct Recorded {
    pub value: u64,
    pub key: Address,
}
