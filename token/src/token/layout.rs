//! Token and Mint account layouts: typed readers over the raw SPL Token bytes,
//! the constraint checks behind the `token::*`/`mint::*` attributes, and the
//! layout validation they share.

use crate::{
    prelude::{Address, Discriminator, NaclacError},
    wrappers::TokenInterface,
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

// SAFETY: `TokenAccount` is a transparent wrapper over `[u8; 165]`, which is `Pod` and `Zeroable`.
unsafe impl crate::prelude::Pod for TokenAccount {}
unsafe impl crate::prelude::Zeroable for TokenAccount {}

// SAFETY: `Mint` is a transparent wrapper over `[u8; 82]`, which is `Pod` and `Zeroable`.
unsafe impl crate::prelude::Pod for Mint {}
unsafe impl crate::prelude::Zeroable for Mint {}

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
impl crate::prelude::PodValidate for TokenAccount {
    const TRIVIAL: bool = true;

    fn validate_bytes(_: &[u8]) -> core::result::Result<(), crate::prelude::PodError> {
        Ok(())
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
impl crate::prelude::NaclacZeroCopy for TokenAccount {}
#[cfg(feature = "bytemuck")]
impl crate::prelude::NaclacZeroCopy for Mint {}

#[cfg(feature = "idl-build")]
impl naclac_idl::idl_build::NaclacIdlBuild for TokenAccount {
    fn get_full_path() -> naclac_idl::__private::String {
        naclac_idl::__private::String::from("TokenAccount")
    }
}

#[cfg(feature = "idl-build")]
impl naclac_idl::idl_build::NaclacIdlBuild for Mint {
    fn get_full_path() -> naclac_idl::__private::String {
        naclac_idl::__private::String::from("Mint")
    }
}

/// Accepts legacy Token or Token-2022 owner; allows trailing TLV bytes (`>=` base length).
impl crate::prelude::ValidateInterfaceLayout for TokenAccount {
    const OWNERS: &'static [Address] = TokenInterface::IDS;

    fn validate_interface_layout(
        data: &[u8],
    ) -> core::result::Result<(), crate::prelude::NaclacError> {
        validate_token_account_layout(data, false)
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

/// Reads `COption<Address>` at `tag_offset`; returns `None` unless tag is `[1, 0, 0, 0]`.
fn read_coption_address(data: &[u8], tag_offset: usize) -> Option<Address> {
    if data[tag_offset..tag_offset + 4] != [1u8, 0, 0, 0] {
        return None;
    }
    let bytes: [u8; 32] = data[tag_offset + 4..tag_offset + 36]
        .try_into()
        .unwrap_or_else(|_| panic!("slice length mismatch"));
    Some(Address::new_from_array(bytes))
}

impl TokenAccount {
    pub fn mint(&self) -> Address {
        let bytes = unsafe { *(self.0.as_ptr() as *const [u8; 32]) };
        Address::new_from_array(bytes)
    }
    pub fn owner(&self) -> Address {
        let bytes = unsafe { *(self.0.as_ptr().add(32) as *const [u8; 32]) };
        Address::new_from_array(bytes)
    }
    pub fn amount(&self) -> u64 {
        let bytes = unsafe { *(self.0.as_ptr().add(64) as *const [u8; 8]) };
        u64::from_le_bytes(bytes)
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
        let bytes: [u8; 8] = self.0[113..121]
            .try_into()
            .unwrap_or_else(|_| panic!("slice length mismatch"));
        Some(u64::from_le_bytes(bytes))
    }
    pub fn delegated_amount(&self) -> u64 {
        let bytes: [u8; 8] = self.0[121..129]
            .try_into()
            .unwrap_or_else(|_| panic!("slice length mismatch"));
        u64::from_le_bytes(bytes)
    }
    pub fn close_authority(&self) -> Option<Address> {
        read_coption_address(&self.0, 129)
    }
}

impl Mint {
    pub fn supply(&self) -> u64 {
        let bytes = unsafe { *(self.0.as_ptr().add(36) as *const [u8; 8]) };
        u64::from_le_bytes(bytes)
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

/// Raw-byte checks backing `#[account(token::*, mint::*, associated_token::*)]` constraints.
impl TokenAccount {
    /// Checks mint field at offset `0..32` against `expected`.
    pub fn check_mint(data: &[u8], expected: &Address) -> core::result::Result<(), NaclacError> {
        if data.len() < 32 {
            return Err(NaclacError::AccountDataTooSmall);
        }
        let actual = Address::new_from_array(
            data[0..32]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        );
        if &actual != expected {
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
        let actual = Address::new_from_array(
            data[32..64]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        );
        if &actual != expected {
            return Err(NaclacError::ConstraintTokenAuthority);
        }
        Ok(())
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
        let actual = Address::new_from_array(
            data[4..36]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        );
        if &actual != expected {
            return Err(NaclacError::ConstraintMintAuthority);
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
        let actual = Address::new_from_array(
            data[50..82]
                .try_into()
                .unwrap_or_else(|_| panic!("slice length mismatch")),
        );
        if &actual != expected {
            return Err(NaclacError::ConstraintMintFreezeAuthority);
        }
        Ok(())
    }
}

/// True only for canonical SPL `COption` tags `[0, 0, 0, 0]` and `[1, 0, 0, 0]`.
fn is_canonical_coption_tag(tag: &[u8]) -> bool {
    tag == [0u8, 0, 0, 0] || tag == [1u8, 0, 0, 0]
}

/// Validates the 165-byte `TokenAccount` layout (`>= 165` when `!exact_len` for TLV bytes),
/// canonical `COption` tags, and `state` in `{1, 2}` (`0` returns `AccountNotInitialized`).
fn validate_token_account_layout(
    data: &[u8],
    exact_len: bool,
) -> core::result::Result<(), NaclacError> {
    let len_ok = if exact_len {
        data.len() == 165
    } else {
        data.len() >= 165
    };
    if !len_ok {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    if !is_canonical_coption_tag(&data[72..76]) // delegate
        || !is_canonical_coption_tag(&data[109..113]) // is_native
        || !is_canonical_coption_tag(&data[129..133])
    // close_authority
    {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    match data[108] {
        0 => Err(NaclacError::AccountNotInitialized),
        1 | 2 => Ok(()),
        _ => Err(NaclacError::InvalidAccountDiscriminator),
    }
}

/// Validates the 82-byte `Mint` layout (`>= 82` when `!exact_len` for TLV bytes),
/// canonical `COption` tags, and `is_initialized == 1` (`0` returns `AccountNotInitialized`).
fn validate_mint_layout(data: &[u8], exact_len: bool) -> core::result::Result<(), NaclacError> {
    let len_ok = if exact_len {
        data.len() == 82
    } else {
        data.len() >= 82
    };
    if !len_ok {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    if !is_canonical_coption_tag(&data[0..4]) // mint_authority
        || !is_canonical_coption_tag(&data[46..50])
    // freeze_authority
    {
        return Err(NaclacError::InvalidAccountDiscriminator);
    }
    match data[45] {
        0 => Err(NaclacError::AccountNotInitialized),
        1 => Ok(()),
        _ => Err(NaclacError::InvalidAccountDiscriminator),
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    /// Proves `read_coption_address` never panics for an in-bounds 36-byte window.
    #[kani::proof]
    fn prove_read_coption_address_within_contract_never_panics() {
        let data: [u8; 165] = kani::any();
        let tag_offset: usize = kani::any();
        kani::assume(tag_offset <= data.len() - 36);
        let _ = read_coption_address(&data, tag_offset);
    }

    /// Proves `read_coption_address` returns `Some` only for the canonical `[1, 0, 0, 0]` tag.
    #[kani::proof]
    fn prove_read_coption_address_correctness() {
        let data: [u8; 36] = kani::any();
        let result = read_coption_address(&data, 0);
        if data[0..4] == [1u8, 0, 0, 0] {
            let got: Option<[u8; 32]> = result.map(|a| a.as_ref().try_into().unwrap());
            assert_eq!(got, Some(data[4..36].try_into().unwrap()));
        } else {
            assert!(
                result.is_none(),
                "any tag other than the canonical Some encoding must decode as None"
            );
        }
    }

    /// Proves `is_canonical_coption_tag` matches only `[0, 0, 0, 0]` and `[1, 0, 0, 0]`.
    #[kani::proof]
    fn prove_is_canonical_coption_tag_correctness() {
        let tag: [u8; 4] = kani::any();
        let expected = tag == [0u8, 0, 0, 0] || tag == [1u8, 0, 0, 0];
        assert_eq!(is_canonical_coption_tag(&tag), expected);
    }

    /// Proves `validate_token_account_layout` never panics on 165-byte input.
    #[kani::proof]
    fn prove_validate_token_account_layout_never_panics() {
        let data: [u8; 165] = kani::any();
        let exact_len: bool = kani::any();
        let _ = validate_token_account_layout(&data, exact_len);
    }

    /// Proves `validate_token_account_layout` never panics with trailing TLV bytes.
    #[kani::proof]
    fn prove_validate_token_account_layout_with_extensions_never_panics() {
        let data: [u8; 200] = kani::any();
        let _ = validate_token_account_layout(&data, false);
    }

    /// Proves `validate_mint_layout` never panics on 82-byte input.
    #[kani::proof]
    fn prove_validate_mint_layout_never_panics() {
        let data: [u8; 82] = kani::any();
        let exact_len: bool = kani::any();
        let _ = validate_mint_layout(&data, exact_len);
    }

    #[kani::proof]
    fn prove_validate_mint_layout_with_extensions_never_panics() {
        let data: [u8; 120] = kani::any();
        let _ = validate_mint_layout(&data, false);
    }

    /// Proves `TokenAccount::check_mint` and `check_authority` never panic on 165-byte input.
    #[kani::proof]
    fn prove_token_account_checks_never_panic() {
        let data: [u8; 165] = kani::any();
        let expected: Address = Address::new_from_array(kani::any());
        let _ = TokenAccount::check_mint(&data, &expected);
        let _ = TokenAccount::check_authority(&data, &expected);
    }

    #[kani::proof]
    fn prove_mint_checks_never_panic() {
        let data: [u8; 82] = kani::any();
        let expected: Address = Address::new_from_array(kani::any());
        let expected_decimals: u8 = kani::any();
        let _ = Mint::check_decimals(&data, expected_decimals);
        let _ = Mint::check_authority(&data, &expected);
        let _ = Mint::check_freeze_authority(&data, &expected);
    }

    /// Proves `TokenAccount::check_mint` succeeds iff bytes `0..32` equal `expected`.
    #[kani::proof]
    fn prove_check_mint_correctness() {
        let data: [u8; 165] = kani::any();
        let expected: Address = Address::new_from_array(kani::any());
        let result = TokenAccount::check_mint(&data, &expected);
        let actual = Address::new_from_array(data[0..32].try_into().unwrap());
        assert_eq!(result.is_ok(), actual == expected);
    }
}
