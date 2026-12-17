use anchor_lang::prelude::*;

#[pod_wrapper]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Color {
    Red,
    Green,
    Blue = 7,
}

#[account]
pub struct Scalars {
    pub big: PodU64,
    pub huge: PodU128,
    pub flag: PodBool,
    pub key: Address,
    pub bytes: [u8; 8],
    pub array: [PodU16; 4],
}

#[account]
pub struct Colors {
    pub color: PodColor,
}

#[account]
pub struct Scores {
    pub scores: PodVec<PodU64, 4>,
}

#[account]
pub struct Slots {
    pub value: PodU64,
}
