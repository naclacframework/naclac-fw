use anchor_lang::prelude::*;

#[event(bytemuck)]
pub struct CounterIncremented {
    pub new_count: u64,
    pub timestamp: i64,
}

#[event(bytemuck)]
pub struct CounterDecremented {
    pub new_count: u64,
    pub timestamp: i64,
}
