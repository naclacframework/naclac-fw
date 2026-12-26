//! Runtime-agnostic account wrappers (`Account`, `Signer`, `Program`, `Remaining`, ...) and the
//! traits `naclac-derive` targets.

pub mod accounts;
mod address_impls;
#[cfg(any(not(feature = "pinocchio"), feature = "wincode"))]
mod boxed;
pub mod cpi_handle;
pub mod interface;
pub mod program;
pub mod remaining;
pub mod serialized_bounds;
pub mod signer;
mod system_account;
mod traits;
mod unchecked_impls;

#[cfg(feature = "bytemuck")]
pub use naclac_pod::{
    decode_pod, decode_validated, encode_pod, Bool, BoolField, FixedString, FixedVec, FixedVecIter,
    Opt, PodError, PodValidate, Unaligned, ZcCodec, ZcEnum, ZcEnumKind, ZcField, ZcStorage,
    ZcString, ZcVec, ZcVecIter,
};
#[cfg(feature = "pinocchio")]
pub use traits::ToRuntimeView;
pub use {
    accounts::*,
    cpi_handle::*,
    interface::*,
    program::*,
    remaining::{ItemCheck, Remaining, RemainingIter, RemainingRules},
    serialized_bounds::{MaxLen1, MaxLen2, MaxLen3, SerializedBounds},
    signer::*,
    system_account::SystemAccount,
    traits::{
        AsRefByteSlice, Discriminator, Id, Ids, NaclacAccount, Owner, ToAddress,
        ToUncheckedAccount, ToUncheckedAccounts, ValidateInterfaceLayout,
    },
};
