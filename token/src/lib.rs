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
pub use token::*;

pub mod prelude {
    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use crate::token::*;

    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use crate::associated_token::{AssociatedTokenCpi, CreateAtaAccounts};

    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use crate::extensions::{
        AccountExtensionType, CpiGuard, DefaultAccountState, DefaultAccountStateCpi, Extension,
        ExtensionAuthorityCpi, ExtensionAuthorityType, Field, GroupMemberPointer,
        GroupMemberPointerCpi, GroupPointer, GroupPointerCpi, ImmutableOwner, ImmutableOwnerCpi,
        InterestBearingConfig, InterestBearingMintCpi, MemoTransfer, MemoTransferCpi,
        MetadataPointer, MetadataPointerCpi, MintCloseAuthority, MintCloseAuthorityCpi,
        NonTransferable, NonTransferableAccount, NonTransferableCpi, PausableAccount,
        PausableConfig, PausableCpi, PermanentDelegate, PermanentDelegateCpi,
        PermissionedBurnCheckedParams, PermissionedBurnConfig, PermissionedBurnCpi, ReallocateCpi,
        ScaledUiAmountConfig, ScaledUiAmountCpi, Token2022Program, TokenGroupCpi,
        TokenGroupMemberInitializeAccounts, TokenInterfaceAccountExtensions, TokenMetadataCpi,
        TokenMetadataInitializeParams, TransferCheckedWithFeeParams, TransferFeeAmount,
        TransferFeeConfig, TransferFeeCpi, TransferHook, TransferHookAccount, TransferHookCpi,
        INFORMATIONAL_MINT_EXTENSIONS, MAX_TRANSFER_FEE_SOURCE_ACCOUNTS,
        TOKEN_METADATA_EXTENSION_TYPE,
    };

    #[cfg(all(feature = "solana", not(feature = "pinocchio")))]
    pub use crate::extensions::TransferCheckedWithHookAccounts;

    #[cfg(feature = "pinocchio")]
    pub use crate::{
        pinocchio_associated_token_account, pinocchio_token, pinocchio_token_2022,
        spl_token_group_interface, spl_token_metadata_interface,
    };

    #[cfg(all(feature = "solana", not(feature = "pinocchio")))]
    pub use crate::{
        spl_associated_token_account, spl_token, spl_token_2022, spl_token_group_interface,
        spl_token_metadata_interface,
    };
    pub use naclac_core::prelude::*;

    #[cfg(any(feature = "solana", feature = "pinocchio"))]
    pub use ::bytemuck::{Pod, Zeroable};
}

#[cfg(feature = "pinocchio")]
pub extern crate pinocchio_associated_token_account;
#[cfg(feature = "pinocchio")]
pub extern crate pinocchio_token;
#[cfg(feature = "pinocchio")]
pub extern crate pinocchio_token_2022;

#[cfg(all(feature = "solana", not(feature = "pinocchio")))]
pub extern crate spl_associated_token_account;
#[cfg(all(feature = "solana", not(feature = "pinocchio")))]
pub extern crate spl_token;
#[cfg(all(feature = "solana", not(feature = "pinocchio")))]
pub extern crate spl_token_2022;

#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub extern crate spl_token_group_interface;
#[cfg(any(feature = "solana", feature = "pinocchio"))]
pub extern crate spl_token_metadata_interface;
