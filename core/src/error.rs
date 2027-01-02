//! The framework error enum and the `ProgramError::Custom` code each variant maps to:
//! `FRAMEWORK_ERROR_BASE + account_index * 100 + variant`.

use crate::prelude::ProgramError;

/// User error range start (`#[error_code]`).
pub const USER_ERROR_BASE: u32 = 6000;

/// Framework error base; `#[error_code]` keeps user codes strictly below this.
pub const FRAMEWORK_ERROR_BASE: u32 = 10_000;

#[cfg_attr(feature = "debug-mode", derive(Debug))]
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum NaclacError {
    ConstraintMut = 1,
    ConstraintSigner = 2,
    ConstraintAddress = 3,
    ConstraintOwner = 4,
    ConstraintRentExempt = 5,
    ConstraintSeeds = 6,
    ConstraintExecutable = 7,
    ConstraintAccountIsNone = 8,
    ProgramIdMismatch = 9,
    AccountDataTooSmall = 10,
    AccountBorrowFailed = 11,
    InvalidInstructionData = 12,
    InsufficientFunds = 13,
    AccountAlreadyInitialized = 14,
    AccountNotInitialized = 15,
    NotEnoughAccountKeys = 16,
    MaxSeedLengthExceeded = 17,
    UnsupportedSysvar = 18,
    InvalidRealloc = 19,
    ArithmeticOverflow = 20,
    Unauthorized = 21,
    InvalidAccountDiscriminator = 22,
    DeserializationFailed = 23,
    SerializationFailed = 24,
    ConstraintDuplicateMutableAccount = 25,
    ConstraintClose = 26,
    TooManyExtraAccounts = 29,
    TooManyCpiAccounts = 30,
    TooManyAccountEntries = 31,
    CapacityExceeded = 32,
    InvalidUtf8 = 33,
    ConstraintDuplicateAccount = 34,
    ConstraintTokenMint = 35,
    ConstraintTokenAuthority = 36,
    ConstraintMintDecimals = 37,
    ConstraintMintAuthority = 38,
    ConstraintMintFreezeAuthority = 39,
    AccountNotMigrated = 40,
    AccountAlreadyMigrated = 41,
    AccountNotSaved = 42,
    CpiDataTooLarge = 43,
    ConstraintTokenExtension = 44,
    ConstraintTokenDelegate = 45,
    ConstraintTokenCloseAuthority = 46,
}

/// Max account index encoded in error codes; matches `naclac-client`.
pub const MAX_ERROR_ACCOUNT_INDEX: usize = 255;

impl NaclacError {
    /// Clamps `index` to [`MAX_ERROR_ACCOUNT_INDEX`] so the code cannot overflow.
    pub const fn to_code(self, index: usize) -> u32 {
        let index = if index > MAX_ERROR_ACCOUNT_INDEX {
            MAX_ERROR_ACCOUNT_INDEX
        } else {
            index
        };
        FRAMEWORK_ERROR_BASE + ((index as u32) * 100) + (self as u32)
    }

    pub fn err(self, index: usize) -> ProgramError {
        ProgramError::Custom(self.to_code(index))
    }
}

// The codes `naclac-pod` converts its errors to must be these variants' codes.
#[cfg(feature = "bytemuck")]
const _: () = {
    assert!(
        NaclacError::InvalidInstructionData.to_code(0) == naclac_pod::INVALID_INSTRUCTION_DATA_CODE
    );
    assert!(NaclacError::CapacityExceeded.to_code(0) == naclac_pod::CAPACITY_EXCEEDED_CODE);
    assert!(NaclacError::InvalidUtf8.to_code(0) == naclac_pod::INVALID_UTF8_CODE);
};

impl From<NaclacError> for ProgramError {
    fn from(e: NaclacError) -> Self {
        ProgramError::Custom(e.to_code(0))
    }
}

#[cfg(kani)]
#[path = "../kani/error.rs"]
mod kani_proofs;
