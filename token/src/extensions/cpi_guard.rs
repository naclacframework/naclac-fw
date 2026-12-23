//! `CpiGuard` token-account extension (read-only: Token-2022 rejects enable/disable inside CPI).

use {
    super::Extension,
    crate::prelude::{Pod, Zeroable},
};

/// Raw 1-byte `CpiGuard` extension (`lock_cpi: bool`).
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct CpiGuard(pub [u8; 1]);

unsafe impl Pod for CpiGuard {}
unsafe impl Zeroable for CpiGuard {}
impl Extension for CpiGuard {
    const TYPE: u16 = 11; // ExtensionType::CpiGuard
    const ACCOUNT_TYPE: u8 = 2; // AccountType::Account
}

impl CpiGuard {
    pub fn lock_cpi(&self) -> bool {
        self.0[0] != 0
    }
}
