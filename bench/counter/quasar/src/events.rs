use quasar_lang::prelude::*;

#[event(discriminator = [219, 181, 183, 220, 88, 58, 114, 198])]
pub struct CounterIncremented {
    pub new_count: u64,
    pub timestamp: i64,
}

#[event(discriminator = [226, 125, 172, 123, 14, 241, 63, 92])]
pub struct CounterDecremented {
    pub new_count: u64,
    pub timestamp: i64,
}
