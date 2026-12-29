//! Public re-export surface exposed through `naclac_lang::prelude`.

#[cfg(feature = "pinocchio")]
pub use crate::cpi::{invoke_signed_pinocchio, invoke_signed_pinocchio_unchecked};
pub use {
    crate::{
        addr::{
            Address, ASSOCIATED_TOKEN_PROGRAM_ID, RENT_SYSVAR_ID, SYSTEM_PROGRAM_ID,
            TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
        },
        args::{read_length_prefixed_items, LengthPrefixedItem, NaclacArgs, NaclacPod},
        context::{
            Bumps, Context, EventCpiAccounts, EventCpiAuthority, EventCpiTag, LoadableAccounts,
            ValidationResult,
        },
        cpi::{
            self, cpi_account_count_fits, AccountMeta, CpiSigner, SignerSeeds, MAX_CPI_ACCOUNTS,
        },
        float_probe::{FloatProbe, NotFloat},
        log::{sol_log_compute_units, sol_log_data},
        pda::{
            derive_program_address, find_bump_for_address, find_program_address,
            find_program_address_const, matches_program_address, verify_canonical_address,
            MAX_PDA_SEEDS, MAX_PDA_SEED_LEN,
        },
        result::NaclacResult,
        return_data::NaclacReturnData,
        seeds::{ConstSeed, SeedPart, SeedsFor},
        sysvar::unix_timestamp,
        unchecked_account::{next_unchecked_account, AccountType, UncheckedAccount},
    },
    naclac_derive::*,
};

pub use crate::result::NaclacResult as Result;

pub use crate::constraint::{
    AccountConstraint, AccountConstraintCreate, AccountConstraintInit, ConstraintCreation,
    ConstraintPhase, ConstraintRule, ConstraintRules, ConstraintValue,
};
pub use crate::error::NaclacError;

#[cfg(any(feature = "bytemuck", feature = "borsh", feature = "wincode"))]
pub use crate::wrappers::{Account, InterfaceAccount, Migration};
pub use crate::wrappers::{
    AsRefByteSlice, AssociatedToken, CpiHandle, CpiHandleMut, Discriminator, Id, Ids, Interface,
    ItemCheck, MaxLen1, MaxLen2, MaxLen3, NaclacAccount, Owner, Program, Remaining, RemainingIter,
    RemainingRules, SerializedBounds, Signer, System, SystemAccount, ToAddress, ToCpiHandle,
    ToCpiHandleMut, ToUncheckedAccount, Token, Token2022, TokenInterface, ValidateInterfaceLayout,
};

#[cfg(feature = "bytemuck")]
pub use crate::wrappers::{
    decode_pod, decode_validated, encode_pod, Bool, BoolField, FixedString, FixedVec, FixedVecIter,
    Loaded, NaclacZeroCopy, Opt, PodError, PodValidate, Unaligned, ZcCodec, ZcEnum, ZcEnumKind,
    ZcField, ZcStorage, ZcString, ZcVec, ZcVecIter,
};

#[cfg(not(feature = "pinocchio"))]
pub use crate::wrappers::ToUncheckedAccounts;

pub use crate::event::EventCpiPayload;
pub use crate::realloc::{grow_with_rent, resize_with_rent, shrink_with_rent, LazyRent};
pub use crate::system_program::{CreateAccountAccounts, SystemTransferAccounts};
pub use crate::{address, base58, declare_id, emit, emit_cpi, impl_naclac_pod, require};
pub use crate::{
    cursor::{
        account_count_error, account_header_check, default_lookup_slots, lookup_slots_with,
        max_lookup_slots, mut_mask_set_bit, AccountBitvec, DuplicateSlots, MAX_ACCOUNT_ENTRIES,
    },
    system_program,
};

#[cfg(any(feature = "pinocchio", not(feature = "debug-mode")))]
pub use crate::msg;
#[cfg(all(not(feature = "pinocchio"), feature = "debug-mode"))]
pub use solana_msg::msg;

pub use alloc::vec;
pub use {
    alloc::{
        boxed::Box,
        format,
        string::{String, ToString},
        vec::Vec,
    },
    core::fmt,
};

#[cfg(feature = "borsh")]
pub use crate::borsh::{self, BorshDeserialize, BorshSerialize};
#[cfg(feature = "bytemuck")]
pub use crate::bytemuck::{self, Pod, Zeroable};
#[cfg(feature = "wincode")]
pub use crate::{wincode, wincode_config};
#[cfg(feature = "borsh")]
pub use borsh::io;
#[cfg(feature = "wincode")]
pub use wincode_derive::{SchemaRead, SchemaWrite};

#[cfg(not(feature = "pinocchio"))]
pub use crate::cpi::sdk::{invoke, invoke_signed};
#[cfg(not(feature = "pinocchio"))]
pub use crate::unchecked_account::{account_handles, UncheckedAccountData};
#[cfg(not(feature = "pinocchio"))]
pub use {
    solana_address,
    solana_clock::Clock,
    solana_get_sysvar::GetSysvar as Sysvar,
    solana_instruction, solana_msg,
    solana_program_error::{ProgramError, ProgramResult},
    solana_rent::Rent,
    solana_system_interface,
};

#[cfg(feature = "pinocchio")]
pub use crate::{
    cursor::{parse_ix_context, AccountCursor, AccountList, AccountsRef},
    result::program_result_to_u64,
    unchecked_account::RefMut,
};
#[cfg(feature = "pinocchio")]
pub use pinocchio::{
    error::ProgramError,
    instruction,
    sysvars::{clock::Clock, rent::Rent, Sysvar},
    Address as PinocchioAddress, ProgramResult,
};
#[cfg(feature = "pinocchio")]
pub use {::pinocchio, pinocchio_system};
