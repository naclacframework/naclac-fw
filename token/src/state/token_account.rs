//! The token account layout, its typed readers and its constraint checks.

use {
    super::{bytes_at, coption_address_is, read_coption_address, validate_token_account_layout},
    crate::{
        prelude::{Address, Discriminator, NaclacError},
        wrappers::TokenInterface,
    },
};

#[cfg_attr(
    feature = "borsh",
    derive(crate::borsh::BorshSerialize, crate::borsh::BorshDeserialize)
)]
#[cfg_attr(feature = "borsh", borsh(crate = "crate::borsh"))]
#[cfg_attr(
    feature = "wincode",
    derive(crate::wincode::SchemaRead, crate::wincode::SchemaWrite)
)]
#[cfg_attr(feature = "wincode", wincode(crate = "crate::wincode"))]
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TokenAccount(pub [u8; 165]);

// SAFETY: `TokenAccount` is a transparent wrapper over `[u8; 165]`, which is `Pod` and `Zeroable`.
unsafe impl crate::prelude::Pod for TokenAccount {}
unsafe impl crate::prelude::Zeroable for TokenAccount {}

impl Discriminator for TokenAccount {
    const DISCRIMINATOR: &'static [u8] = &[];
    const PROGRAM_OWNED: bool = false;
    const SHARE_LOAD_CHECKS: bool = true;

    /// Legacy Token program only; use `InterfaceAccount<TokenAccount>` to accept Token-2022.
    fn validate_account(
        info: &crate::prelude::UncheckedAccount,
        index: usize,
    ) -> crate::prelude::Result<()> {
        // SAFETY: the check only reads the bytes.
        Self::validate_loaded(info, unsafe { info.read_data() }?, index)
    }

    fn validate_loaded(
        info: &crate::prelude::UncheckedAccount,
        data: &[u8],
        index: usize,
    ) -> crate::prelude::Result<()> {
        if crate::prelude::Owner::program_owner(info) != crate::prelude::TOKEN_PROGRAM_ID {
            return Err(crate::prelude::NaclacError::ConstraintOwner.err(index));
        }
        validate_token_account_layout(data, true).map_err(|e| e.err(index))
    }
}

/// The raw layout is validated by `Discriminator::validate_account`, not here.
#[cfg(feature = "bytemuck")]
impl crate::prelude::PodValidate for TokenAccount {
    const TRIVIAL: bool = true;

    fn validate_bytes(_: &[u8]) -> core::result::Result<(), crate::prelude::PodError> {
        Ok(())
    }
}

#[cfg(feature = "bytemuck")]
impl crate::prelude::NaclacZeroCopy for TokenAccount {}

#[cfg(feature = "idl-build")]
impl naclac_idl::idl_build::NaclacIdlBuild for TokenAccount {
    fn get_full_path() -> naclac_idl::__private::String {
        naclac_idl::__private::String::from("TokenAccount")
    }
}

/// Accepts legacy Token or Token-2022 owner; allows trailing TLV bytes.
impl crate::prelude::ValidateInterfaceLayout for TokenAccount {
    const OWNERS: &'static [Address] = TokenInterface::IDS;

    fn validate_interface_layout(
        data: &[u8],
    ) -> core::result::Result<(), crate::prelude::NaclacError> {
        validate_token_account_layout(data, false)
    }
}

impl TokenAccount {
    pub fn mint(&self) -> Address {
        Address::new_from_array(bytes_at(&self.0, 0))
    }
    pub fn owner(&self) -> Address {
        Address::new_from_array(bytes_at(&self.0, 32))
    }
    pub fn amount(&self) -> u64 {
        u64::from_le_bytes(bytes_at(&self.0, 64))
    }
    pub fn delegate(&self) -> Option<Address> {
        read_coption_address(&self.0, 72)
    }
    /// SPL `AccountState`: `0` = uninitialized, `1` = initialized, `2` = frozen.
    pub fn state(&self) -> u8 {
        self.0[108]
    }
    pub fn is_frozen(&self) -> bool {
        self.state() == 2
    }
    /// Rent-exempt reserve if this is a wrapped-SOL account, else `None`.
    pub fn is_native(&self) -> Option<u64> {
        if self.0[109..113] != [1u8, 0, 0, 0] {
            return None;
        }
        Some(u64::from_le_bytes(bytes_at(&self.0, 113)))
    }
    pub fn delegated_amount(&self) -> u64 {
        u64::from_le_bytes(bytes_at(&self.0, 121))
    }
    pub fn close_authority(&self) -> Option<Address> {
        read_coption_address(&self.0, 129)
    }
}

/// Raw-byte checks backing `#[account(token::*, mint::*, associated_token::*)]` constraints.
impl TokenAccount {
    /// Checks mint field at offset `0..32` against `expected`.
    pub fn check_mint(data: &[u8], expected: &Address) -> core::result::Result<(), NaclacError> {
        if data.len() < 32 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if &Address::new_from_array(bytes_at(data, 0)) != expected {
            return Err(NaclacError::ConstraintTokenMint);
        }
        Ok(())
    }

    /// Checks owner/authority field at offset `32..64` against `expected`.
    pub fn check_authority(
        data: &[u8],
        expected: &Address,
    ) -> core::result::Result<(), NaclacError> {
        if data.len() < 64 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if &Address::new_from_array(bytes_at(data, 32)) != expected {
            return Err(NaclacError::ConstraintTokenAuthority);
        }
        Ok(())
    }

    /// Checks the delegate, where `None` is nobody.
    pub fn check_delegate(
        data: &[u8],
        expected: Option<&Address>,
    ) -> core::result::Result<(), NaclacError> {
        if data.len() < 165 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if !coption_address_is(data, 72, expected) {
            return Err(NaclacError::ConstraintTokenDelegate);
        }
        Ok(())
    }

    /// Checks the close authority, where `None` is nobody.
    pub fn check_close_authority(
        data: &[u8],
        expected: Option<&Address>,
    ) -> core::result::Result<(), NaclacError> {
        if data.len() < 165 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if !coption_address_is(data, 129, expected) {
            return Err(NaclacError::ConstraintTokenCloseAuthority);
        }
        Ok(())
    }
}
