use anchor_lang::prelude::*;

pub const MAX_MEMBERS: usize = 5;
pub const NOTE_SIZE: u64 = 57;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum Status {
    Active,
    Paused,
}

#[account]
#[derive(InitSpace)]
pub struct Treasury {
    pub admin: Pubkey,
    pub bump: u8,
    pub vault_bump: u8,
    pub threshold: u8,
    pub status: Status,
    pub next_id: u64,
    pub total_deposited: u64,
    #[max_len(5)]
    pub members: Vec<Pubkey>,
}

#[account]
#[derive(InitSpace)]
pub struct Proposal {
    pub treasury: Pubkey,
    pub id: u64,
    pub proposer: Pubkey,
    pub recipient: Pubkey,
    pub amount: u64,
    pub deadline: i64,
    pub executed: bool,
    pub bump: u8,
    #[max_len(5)]
    pub approvals: Vec<Pubkey>,
}

#[account]
#[derive(InitSpace)]
pub struct Note {
    pub authority: Pubkey,
    pub id: u64,
    pub count: u64,
    pub bump: u8,
}

/// What `migrate_note` turns a `Note` into.
#[account]
#[derive(InitSpace)]
pub struct NoteV2 {
    pub authority: Pubkey,
    pub id: u64,
    pub count: u64,
    pub limit: u64,
    pub bump: u8,
}
