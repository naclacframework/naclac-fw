use quasar_lang::prelude::*;

pub const MAX_MEMBERS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, QuasarSerialize)]
#[repr(u8)]
pub enum Status {
    Active = 0,
    Paused = 1,
}

#[account(discriminator = [238, 239, 123, 238, 89, 1, 168, 253], fixed_capacity)]
#[seeds(b"treasury", admin: Address)]
pub struct Treasury {
    pub admin: Address,
    pub bump: u8,
    pub vault_bump: u8,
    pub threshold: u8,
    pub status: Status,
    pub next_id: u64,
    pub total_deposited: u64,
    pub members: Vec<Address, 5>,
}

#[derive(Seeds)]
#[seeds(b"vault", treasury: Address)]
pub struct VaultPda;

#[account(discriminator = [26, 94, 189, 187, 116, 136, 53, 33], fixed_capacity)]
#[seeds(b"proposal", treasury: Address, id: u64)]
pub struct Proposal {
    pub treasury: Address,
    pub id: u64,
    pub proposer: Address,
    pub recipient: Address,
    pub amount: u64,
    pub deadline: i64,
    pub executed: bool,
    pub bump: u8,
    pub approvals: Vec<Address, 5>,
}

#[account(discriminator = [203, 75, 252, 196, 81, 210, 122, 126])]
#[seeds(b"note", authority: Address, id: u64)]
pub struct Note {
    pub authority: Address,
    pub id: u64,
    pub count: u64,
    pub bump: u8,
}

/// What `migrate_note` turns a `Note` into.
#[account(discriminator = [133, 11, 165, 36, 202, 193, 149, 54])]
#[seeds(b"note", authority: Address, id: u64)]
pub struct NoteV2 {
    pub authority: Address,
    pub id: u64,
    pub count: u64,
    pub limit: u64,
    pub bump: u8,
}
