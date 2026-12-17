use quasar_lang::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, QuasarSerialize)]
#[repr(u8)]
pub enum Color {
    Red = 0,
    Green = 1,
    Blue = 7,
}

#[account(discriminator = [5, 28, 64, 212, 230, 239, 43, 131])]
#[seeds(b"scalars", authority: Address)]
pub struct Scalars {
    pub big: u64,
    pub huge: u128,
    pub flag: bool,
    pub key: Address,
    pub bytes: [u8; 8],
}

#[account(discriminator = [53, 115, 94, 49, 97, 76, 12, 21])]
#[seeds(b"colors", authority: Address)]
pub struct Colors {
    pub color: Color,
}

#[account(discriminator = [93, 148, 26, 224, 3, 31, 24, 103])]
#[seeds(b"maybes", authority: Address)]
pub struct Maybes {
    pub maybe: Option<u64>,
}

#[account(discriminator = [3, 209, 136, 174, 119, 96, 162, 243], fixed_capacity)]
#[seeds(b"scores", authority: Address)]
pub struct Scores {
    pub scores: Vec<PodU64, 4>,
}

#[account(discriminator = [234, 155, 161, 197, 71, 176, 225, 105], fixed_capacity)]
#[seeds(b"labels", authority: Address)]
pub struct Labels {
    pub label: String<16>,
}

#[account(discriminator = [241, 116, 176, 179, 229, 206, 196, 82])]
#[seeds(b"slots", authority: Address)]
pub struct Slots {
    pub value: u64,
}
