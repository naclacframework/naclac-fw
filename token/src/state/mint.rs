//! The mint layout, its typed readers and its constraint checks.

use {
    super::{bytes_at, coption_address_is, read_coption_address, validate_mint_layout},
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
pub struct Mint(pub [u8; 82]);

// SAFETY: `Mint` is a transparent wrapper over `[u8; 82]`, which is `Pod` and `Zeroable`.
unsafe impl crate::prelude::Pod for Mint {}
unsafe impl crate::prelude::Zeroable for Mint {}

impl Discriminator for Mint {
    const DISCRIMINATOR: &'static [u8] = &[];
    const PROGRAM_OWNED: bool = false;
    const SHARE_LOAD_CHECKS: bool = true;

    /// Legacy Token program only; use `InterfaceAccount<Mint>` to accept Token-2022.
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
        validate_mint_layout(data, true).map_err(|e| e.err(index))
    }
}

/// The raw layout is validated by `Discriminator::validate_account`, not here.
#[cfg(feature = "bytemuck")]
impl crate::prelude::PodValidate for Mint {
    const TRIVIAL: bool = true;

    fn validate_bytes(_: &[u8]) -> core::result::Result<(), crate::prelude::PodError> {
        Ok(())
    }
}

#[cfg(feature = "bytemuck")]
impl crate::prelude::NaclacZeroCopy for Mint {}

#[cfg(feature = "idl-build")]
impl naclac_idl::idl_build::NaclacIdlBuild for Mint {
    fn get_full_path() -> naclac_idl::__private::String {
        naclac_idl::__private::String::from("Mint")
    }
}

impl crate::prelude::ValidateInterfaceLayout for Mint {
    const OWNERS: &'static [Address] = TokenInterface::IDS;

    fn validate_interface_layout(
        data: &[u8],
    ) -> core::result::Result<(), crate::prelude::NaclacError> {
        validate_mint_layout(data, false)
    }
}

impl Mint {
    pub fn supply(&self) -> u64 {
        u64::from_le_bytes(bytes_at(&self.0, 36))
    }
    pub fn decimals(&self) -> u8 {
        self.0[44]
    }
    pub fn mint_authority(&self) -> Option<Address> {
        read_coption_address(&self.0, 0)
    }
    pub fn freeze_authority(&self) -> Option<Address> {
        read_coption_address(&self.0, 46)
    }
    pub fn is_initialized(&self) -> bool {
        self.0[45] != 0
    }
}

impl Mint {
    /// Checks decimals byte at offset `44` against `expected`.
    pub fn check_decimals(data: &[u8], expected: u8) -> core::result::Result<(), NaclacError> {
        if data.len() < 82 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if data[44] != expected {
            return Err(NaclacError::ConstraintMintDecimals);
        }
        Ok(())
    }

    /// Checks mint-authority `COption` (`0..4` tag, `4..36` addr); errors if `None` or mismatched.
    pub fn check_authority(
        data: &[u8],
        expected: &Address,
    ) -> core::result::Result<(), NaclacError> {
        if data.len() < 82 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if data[0..4] != [1u8, 0, 0, 0] {
            return Err(NaclacError::Unauthorized);
        }
        if &Address::new_from_array(bytes_at(data, 4)) != expected {
            return Err(NaclacError::ConstraintMintAuthority);
        }
        Ok(())
    }

    /// Checks that nobody is the mint authority.
    pub fn check_no_authority(data: &[u8]) -> core::result::Result<(), NaclacError> {
        if data.len() < 82 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if !coption_address_is(data, 0, None) {
            return Err(NaclacError::ConstraintMintAuthority);
        }
        Ok(())
    }

    /// Checks that nobody is the freeze authority.
    pub fn check_no_freeze_authority(data: &[u8]) -> core::result::Result<(), NaclacError> {
        if data.len() < 82 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if !coption_address_is(data, 46, None) {
            return Err(NaclacError::ConstraintMintFreezeAuthority);
        }
        Ok(())
    }

    /// Checks freeze-authority `COption` (`46..50` tag, `50..82` addr); errors if `None`/mismatch.
    pub fn check_freeze_authority(
        data: &[u8],
        expected: &Address,
    ) -> core::result::Result<(), NaclacError> {
        if data.len() < 82 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        if data[46..50] != [1u8, 0, 0, 0] {
            return Err(NaclacError::Unauthorized);
        }
        if &Address::new_from_array(bytes_at(data, 50)) != expected {
            return Err(NaclacError::ConstraintMintFreezeAuthority);
        }
        Ok(())
    }
}
