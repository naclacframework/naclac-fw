// `#[account]` and `#[event]` keep the attributes written on them, derive only the
// `Clone`/`Copy`/`Default` the user did not, and accept tuple and unit accounts.
use naclac_lang::prelude::*;

/// A counter.
#[account]
#[derive(Debug, PartialEq, Clone)]
pub struct Counter {
    /// The count.
    pub count: u64,
}

#[account]
pub struct Pair(pub u64, pub u8);

#[account]
pub struct Marker;

/// A swap happened.
#[event]
#[derive(Debug, Clone, Default)]
pub struct Swapped {
    /// The amount.
    pub amount: u64,
}

fn main() {
    let counter = Counter { count: 1 };
    assert!(counter == counter.clone());
    let _ = Pair(1, 2);
    let _ = Marker;
    let _ = Swapped::default().clone();
}
