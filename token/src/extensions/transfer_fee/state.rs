//! The `TransferFeeConfig` (mint) and `TransferFeeAmount` (token-account) extensions and the
//! fee arithmetic over them.

use {
    super::super::{read_optional_address, read_u16, read_u64, Extension},
    crate::prelude::{Address, Pod, Zeroable},
};

/// Raw 108-byte `TransferFeeConfig` mint extension (authorities, withheld fees, older/newer fees).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferFeeConfig(pub [u8; 108]);

unsafe impl Pod for TransferFeeConfig {}
unsafe impl Zeroable for TransferFeeConfig {}
impl Extension for TransferFeeConfig {
    const TYPE: u16 = 1; // ExtensionType::TransferFeeConfig
    const ACCOUNT_TYPE: u8 = 1; // AccountType::Mint
}

impl TransferFeeConfig {
    pub fn transfer_fee_config_authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 0)
    }
    pub fn withdraw_withheld_authority(&self) -> Option<Address> {
        read_optional_address(&self.0, 32)
    }
    /// Withheld transfer fees already moved to the mint, pending withdrawal.
    pub fn withheld_amount(&self) -> u64 {
        read_u64(&self.0, 64)
    }
    pub fn older_transfer_fee_epoch(&self) -> u64 {
        read_u64(&self.0, 72)
    }
    pub fn older_transfer_fee_maximum_fee(&self) -> u64 {
        read_u64(&self.0, 80)
    }
    pub fn older_transfer_fee_basis_points(&self) -> u16 {
        read_u16(&self.0, 88)
    }
    pub fn newer_transfer_fee_epoch(&self) -> u64 {
        read_u64(&self.0, 90)
    }
    pub fn newer_transfer_fee_maximum_fee(&self) -> u64 {
        read_u64(&self.0, 98)
    }
    pub fn newer_transfer_fee_basis_points(&self) -> u16 {
        read_u16(&self.0, 106)
    }

    /// Active `(basis_points, maximum_fee)` at `current_epoch`.
    pub(super) fn active_rate(&self, current_epoch: u64) -> (u16, u64) {
        if current_epoch >= self.newer_transfer_fee_epoch() {
            (
                self.newer_transfer_fee_basis_points(),
                self.newer_transfer_fee_maximum_fee(),
            )
        } else {
            (
                self.older_transfer_fee_basis_points(),
                self.older_transfer_fee_maximum_fee(),
            )
        }
    }

    /// Fee withheld from `pre_fee_amount` at `current_epoch` (ceiling div, capped at max fee).
    pub fn calculate_fee(&self, current_epoch: u64, pre_fee_amount: u64) -> Option<u64> {
        let (basis_points, maximum_fee) = self.active_rate(current_epoch);
        if basis_points == 0 || pre_fee_amount == 0 {
            return Some(0);
        }
        let numerator = (pre_fee_amount as u128).checked_mul(basis_points as u128)?;
        let raw_fee = ceil_div_u128(numerator, 10_000)?;
        let raw_fee: u64 = raw_fee.try_into().ok()?;
        Some(raw_fee.min(maximum_fee))
    }

    /// Net amount received after subtracting `calculate_fee(current_epoch, pre_fee_amount)`.
    pub fn calculate_post_fee_amount(
        &self,
        current_epoch: u64,
        pre_fee_amount: u64,
    ) -> Option<u64> {
        pre_fee_amount.checked_sub(self.calculate_fee(current_epoch, pre_fee_amount)?)
    }
}

/// Raw 8-byte `TransferFeeAmount` token-account extension (unharvested withheld fees).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct TransferFeeAmount(pub [u8; 8]);

unsafe impl Pod for TransferFeeAmount {}
unsafe impl Zeroable for TransferFeeAmount {}
impl Extension for TransferFeeAmount {
    const TYPE: u16 = 2; // ExtensionType::TransferFeeAmount
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

impl TransferFeeAmount {
    pub fn withheld_amount(&self) -> u64 {
        read_u64(&self.0, 0)
    }
}

pub(super) fn ceil_div_u128(numerator: u128, denominator: u128) -> Option<u128> {
    numerator
        .checked_add(denominator)?
        .checked_sub(1)?
        .checked_div(denominator)
}
