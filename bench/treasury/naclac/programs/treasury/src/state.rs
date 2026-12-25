use naclac_lang::prelude::*;

pub const MAX_MEMBERS: usize = 5;

#[defined_type]
#[repr(u8)]
#[derive(PartialEq, Eq)]
pub enum Status {
    Active,
    Paused,
}

#[account]
#[seeds(b"treasury", admin, bump = bump)]
pub struct Treasury {
    pub admin: Address,
    pub bump: u8,
    pub vault_bump: u8,
    pub threshold: u8,
    pub status: ZcEnum<Status>,
    pub next_id: u64,
    pub total_deposited: u64,
    pub members: FixedVec<Address, MAX_MEMBERS>,
}

#[account]
#[seeds(b"proposal", treasury, id, bump = bump)]
pub struct Proposal {
    pub treasury: Address,
    pub id: u64,
    pub proposer: Address,
    pub recipient: Address,
    pub amount: u64,
    pub deadline: i64,
    pub executed: Bool,
    pub bump: u8,
    pub approvals: FixedVec<Address, MAX_MEMBERS>,
}

#[account]
#[seeds(b"note", authority, id, bump = bump)]
pub struct Note {
    pub authority: Address,
    pub id: u64,
    pub count: u64,
    pub bump: u8,
}

/// What `migrate_note` turns a `Note` into.
#[account]
#[seeds(b"note", authority, id, bump = bump)]
pub struct NoteV2 {
    pub authority: Address,
    pub id: u64,
    pub count: u64,
    pub limit: u64,
    pub bump: u8,
}

#[derive(Seeds)]
#[seeds(b"vault", treasury: Address)]
pub struct VaultPda;
