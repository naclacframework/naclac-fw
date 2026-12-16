use naclac_lang::prelude::*;

#[error_code]
pub enum TreasuryError {
    InvalidThreshold,
    MembersFull,
    AlreadyMember,
    NotAMember,
    BelowThreshold,
    Paused,
    SameStatus,
    ZeroAmount,
    Overflow,
    InvalidProposalId,
    DeadlinePassed,
    AlreadyApproved,
    AlreadyExecuted,
    NotExecuted,
    NotEnoughApprovals,
    InsufficientFunds,
    NotNoteAuthority,
    InsufficientCount,
    InvalidSpace,
}
