#![no_std]

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub(crate) use naclac_core::cpi;

#[cfg(feature = "borsh")]
pub(crate) use naclac_core::borsh;

#[cfg(feature = "wincode")]
pub(crate) use naclac_core::wincode;
pub(crate) use naclac_core::wrappers;

extern crate alloc;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;

#[cfg(all(test, miri))]
#[path = "../miri/mod.rs"]
mod miri;

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub mod token;

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub mod associated_token;

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub mod constraints;

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub mod extensions;

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub(crate) mod state;

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub use token::*;

pub mod prelude {
    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use crate::token::*;

    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use crate::{
        associated_token::{AssociatedTokenCpi, CreateAtaAccounts},
        constraints::extensions::AccountState,
    };

    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use crate::extensions::{
        AccountExtensionType, AdditionalFields, CpiGuard, DefaultAccountState,
        DefaultAccountStateCpi, Extension, ExtensionAuthorityCpi, ExtensionAuthorityType, Field,
        GroupMemberPointer, GroupMemberPointerCpi, GroupPointer, GroupPointerCpi, ImmutableOwner,
        ImmutableOwnerCpi, InterestBearingConfig, InterestBearingMintCpi, MemoTransfer,
        MemoTransferCpi, MetadataPointer, MetadataPointerCpi, MintCloseAuthority,
        MintCloseAuthorityCpi, MintTokenMetadata, NonTransferable, NonTransferableAccount,
        NonTransferableCpi, PausableAccount, PausableConfig, PausableCpi, PermanentDelegate,
        PermanentDelegateCpi, PermissionedBurnCheckedParams, PermissionedBurnConfig,
        PermissionedBurnCpi, ReallocateCpi, ScaledUiAmountConfig, ScaledUiAmountCpi,
        Token2022Program, TokenGroup, TokenGroupCpi, TokenGroupMember,
        TokenGroupMemberInitializeAccounts, TokenInterfaceAccountExtensions, TokenMetadata,
        TokenMetadataCpi, TokenMetadataInitializeParams, TransferCheckedWithFeeParams,
        TransferCheckedWithHookAccounts, TransferFeeAmount, TransferFeeConfig, TransferFeeCpi,
        TransferHook, TransferHookAccount, TransferHookCpi, INFORMATIONAL_MINT_EXTENSIONS,
        MAX_TRANSFER_FEE_SOURCE_ACCOUNTS, MAX_TRANSFER_HOOK_EXTRA_ACCOUNTS,
        TOKEN_METADATA_EXTENSION_TYPE,
    };

    pub use naclac_core::prelude::*;

    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use ::bytemuck::{Pod, Zeroable};
}
