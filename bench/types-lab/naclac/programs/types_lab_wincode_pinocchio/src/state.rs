use naclac_lang::prelude::*;

#[defined_type]
#[derive(Copy, PartialEq, Eq)]
pub enum Color {
    Red,
    Green,
    Blue = 7,
}

#[defined_type]
#[derive(Copy, PartialEq, Eq)]
pub enum Action {
    Pause,
    SetFee { fee_bps: u16 },
    Transfer { amount: u64, to: Address },
}

#[instruction_args]
pub struct ArrayArgs {
    pub value: [u16; 4],
}

#[account]
#[seeds(b"scalars", authority: Address)]
pub struct Scalars {
    pub big: u64,
    pub huge: u128,
    pub flag: bool,
    pub key: Address,
    pub bytes: [u8; 8],
    pub array: [u16; 4],
}

#[account]
#[seeds(b"colors", authority: Address)]
pub struct Colors {
    pub color: Color,
}

#[account]
#[seeds(b"actions", authority: Address)]
pub struct Actions {
    pub action: Action,
}

#[account]
#[seeds(b"maybes", authority: Address)]
pub struct Maybes {
    pub maybe: Option<u64>,
}

#[account]
#[seeds(b"scores", authority: Address)]
pub struct Scores {
    #[max_len(4)]
    pub scores: Vec<u64>,
}

#[account]
#[seeds(b"labels", authority: Address)]
pub struct Labels {
    #[max_len(16)]
    pub label: String,
}

#[account]
#[seeds(b"slots", authority: Address)]
pub struct Slots {
    pub value: u64,
}
