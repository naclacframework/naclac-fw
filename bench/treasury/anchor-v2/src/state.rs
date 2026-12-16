use anchor_lang::prelude::*;

pub const MAX_MEMBERS: usize = 5;
pub const NOTE_SIZE: u64 = 57;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    Active = 0,
    Paused = 1,
}

impl Status {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Status::Active),
            1 => Some(Status::Paused),
            _ => None,
        }
    }

    pub fn from_arg(value: u8) -> Result<Self> {
        Self::from_u8(value).ok_or(ProgramError::InvalidInstructionData)
    }

    pub fn from_stored(value: u8) -> Result<Self> {
        Self::from_u8(value).ok_or(ProgramError::InvalidAccountData)
    }
}

#[account]
pub struct Treasury {
    pub admin: Address,
    pub bump: u8,
    pub vault_bump: u8,
    pub threshold: u8,
    pub status: u8,
    pub next_id: PodU64,
    pub total_deposited: PodU64,
    pub members: PodVec<Address, MAX_MEMBERS>,
}

#[account]
pub struct Proposal {
    pub treasury: Address,
    pub id: PodU64,
    pub proposer: Address,
    pub recipient: Address,
    pub amount: PodU64,
    pub deadline: PodI64,
    pub executed: PodBool,
    pub bump: u8,
    pub approvals: PodVec<Address, MAX_MEMBERS>,
}

#[account]
pub struct Note {
    pub authority: Address,
    pub id: PodU64,
    pub count: PodU64,
    pub bump: u8,
}
