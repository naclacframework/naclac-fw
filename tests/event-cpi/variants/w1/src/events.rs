use naclac_lang::prelude::*;

#[event(discriminator = [9, 8, 7, 6])]
pub struct Ticked {
    pub n: u64,
}

#[event(discriminator = [5, 4, 3, 2])]
pub struct Bulky {
    pub payload: [[u8; 32]; 19],
}
