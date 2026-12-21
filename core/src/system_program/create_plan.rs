//! The System Program instruction that creates an account, chosen from the lamports the target
//! already holds. Both runtimes build their create CPI from it, so they send the same accounts
//! and the same bytes.

/// `CreateAccount` (discriminant 0, accounts `[payer, new account]`) for a target with no
/// lamports, or `CreateAccountAllowPrefund` (SIMD-0312, discriminant 13, accounts
/// `[new account]` plus the payer only when it funds a shortfall) for one that already holds
/// some, as `pinocchio_system::instructions::CreateAccountAllowPrefund` builds it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CreatePlan {
    pub(crate) discriminant: u32,
    pub(crate) amount: u64,
    pub(crate) payer_funds: bool,
}

impl CreatePlan {
    /// The instruction for a target that holds `current` lamports and must end with `lamports`.
    pub(crate) const fn new(current: u64, lamports: u64) -> Self {
        if current == 0 {
            return Self::plain(lamports);
        }
        let shortfall = lamports.saturating_sub(current);
        Self {
            discriminant: 13,
            amount: shortfall,
            payer_funds: shortfall != 0,
        }
    }

    /// Plain `CreateAccount`, which fails if the target already holds lamports.
    pub(crate) const fn plain(lamports: u64) -> Self {
        Self {
            discriminant: 0,
            amount: lamports,
            payer_funds: true,
        }
    }

    /// The instruction's accounts in order, and how many of the two it passes.
    pub(crate) fn accounts<A: Copy>(&self, payer: A, new_account: A) -> ([A; 2], usize) {
        if self.discriminant == 0 {
            ([payer, new_account], 2)
        } else if self.payer_funds {
            ([new_account, payer], 2)
        } else {
            ([new_account, payer], 1)
        }
    }

    /// `[discriminant: u32, amount: u64, space: u64, owner: [u8; 32]]`, little-endian.
    pub(crate) fn data(&self, space: u64, owner: &[u8; 32]) -> [u8; 52] {
        let mut data = [0u8; 52];
        data[0..4].copy_from_slice(&self.discriminant.to_le_bytes());
        data[4..12].copy_from_slice(&self.amount.to_le_bytes());
        data[12..20].copy_from_slice(&space.to_le_bytes());
        data[20..52].copy_from_slice(owner);
        data
    }
}

#[cfg(test)]
#[path = "../../tests/unit/system_program/create_plan.rs"]
mod tests;
