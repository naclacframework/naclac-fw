use anchor_lang::prelude::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
#[repr(u8)]
#[borsh(use_discriminant = true)]
pub enum Color {
    Red,
    Green,
    Blue = 7,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum Action {
    Pause,
    SetFee { fee_bps: u16 },
    Transfer { amount: u64, to: Pubkey },
}

#[account]
#[derive(InitSpace)]
pub struct Scalars {
    pub big: u64,
    pub huge: u128,
    pub flag: bool,
    pub key: Pubkey,
    pub bytes: [u8; 8],
    pub array: [u16; 4],
}

#[account]
#[derive(InitSpace)]
pub struct Colors {
    pub color: Color,
}

#[account]
#[derive(InitSpace)]
pub struct Actions {
    pub action: Action,
}

#[account]
#[derive(InitSpace)]
pub struct Maybes {
    pub maybe: Option<u64>,
}

#[account]
#[derive(InitSpace)]
pub struct Scores {
    #[max_len(4)]
    pub scores: Vec<u64>,
}

#[account]
#[derive(InitSpace)]
pub struct Labels {
    #[max_len(16)]
    pub label: String,
}

#[account]
#[derive(InitSpace)]
pub struct Slots {
    pub value: u64,
}
