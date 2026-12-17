use naclac_lang::prelude::*;

#[defined_type]
#[repr(u8)]
#[derive(PartialEq, Eq)]
pub enum Color {
    Red,
    Green,
    Blue = 7,
}

#[defined_type]
#[repr(u8)]
#[derive(PartialEq, Eq)]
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
    pub flag: Bool,
    pub key: Address,
    pub bytes: [u8; 8],
    pub array: [u16; 4],
}

#[account]
#[seeds(b"colors", authority: Address)]
pub struct Colors {
    pub color: ZcEnum<Color>,
}

#[account]
#[seeds(b"actions", authority: Address)]
pub struct Actions {
    pub action: ZcEnum<Action>,
}

#[account]
#[seeds(b"maybes", authority: Address)]
pub struct Maybes {
    pub maybe: Opt<u64>,
}

#[account]
#[seeds(b"scores", authority: Address)]
pub struct Scores {
    pub scores: FixedVec<u64, 4>,
}

#[account]
#[seeds(b"labels", authority: Address)]
pub struct Labels {
    pub label: FixedString<16>,
}

#[account]
#[seeds(b"slots", authority: Address)]
pub struct Slots {
    pub value: u64,
}
