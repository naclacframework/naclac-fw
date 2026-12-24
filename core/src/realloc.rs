//! `resize_with_rent` (used by `#[account(realloc = ..)]`) and `LazyRent`.

use {
    crate::prelude::{Rent, Result, Sysvar, ToCpiHandleMut, ToUncheckedAccount},
    core::cell::OnceCell,
};

/// Caches the `Rent` sysvar on first lookup for repeated balance queries.
#[derive(Default)]
pub struct LazyRent {
    rent: OnceCell<Rent>,
}

impl LazyRent {
    pub fn minimum_balance(&self, space: usize) -> Result<u64> {
        match self.rent.get() {
            Some(rent) => minimum_balance_under(rent, space),
            None => {
                let rent = <Rent as Sysvar>::get()?;
                let balance = minimum_balance_under(&rent, space);
                let _ = self.rent.set(rent);
                balance
            }
        }
    }
}

#[cfg(feature = "pinocchio")]
fn minimum_balance_under(rent: &Rent, space: usize) -> Result<u64> {
    rent.try_minimum_balance(space)
}

/// Must match pinocchio's `Rent::try_minimum_balance` and both limits.
#[cfg(not(feature = "pinocchio"))]
fn minimum_balance_under(rent: &Rent, space: usize) -> Result<u64> {
    const MAX_PERMITTED_DATA_LENGTH: u64 = 10 * 1024 * 1024;
    const MAX_LAMPORTS_PER_BYTE: u64 = 1_759_197_129_867;

    if space as u64 > MAX_PERMITTED_DATA_LENGTH || rent.lamports_per_byte > MAX_LAMPORTS_PER_BYTE {
        return Err(crate::prelude::ProgramError::InvalidArgument);
    }
    Ok((solana_rent::ACCOUNT_STORAGE_OVERHEAD + space as u64) * rent.lamports_per_byte)
}

/// Resizes `target` to `new_space` and settles rent delta with `payer`.
/// No-op when length already matches `new_space`.
pub fn resize_with_rent<T, P>(target: &mut T, payer: &mut P, new_space: usize) -> Result<()>
where
    T: ToUncheckedAccount + for<'a> ToCpiHandleMut<'a>,
    P: ToUncheckedAccount + for<'a> ToCpiHandleMut<'a>,
{
    let target_info = target.to_unchecked_account();

    if target_info.data_len()? == new_space {
        return Ok(());
    }

    let current_lamports = target_info.lamports()?;
    let required_lamports = minimum_balance_under(&<Rent as Sysvar>::get()?, new_space)?;

    if required_lamports > current_lamports {
        // Payer is System-owned, so growing debits it via CPI.
        let diff = required_lamports.saturating_sub(current_lamports);
        crate::system_program::transfer(
            payer.to_cpi_handle_mut(),
            target.to_cpi_handle_mut(),
            diff,
        )?;
    } else if current_lamports > required_lamports {
        // Target is program-owned, so shrinking refunds directly.
        let refund = current_lamports.saturating_sub(required_lamports);
        payer.to_unchecked_account().add_lamports(refund)?;
        target_info.sub_lamports(refund)?;
    }

    target.to_cpi_handle_mut().resize(new_space)
}

#[cfg(test)]
#[path = "../tests/unit/realloc.rs"]
mod tests;
