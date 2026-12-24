//! Resizing with rent, as `#[account(realloc = ..)]` does it, and `LazyRent`.

use {
    crate::prelude::{CpiHandleMut, Rent, Result, Sysvar, ToCpiHandleMut, ToUncheckedAccount},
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

/// What a resize returns to the payer: the rent of the removed bytes, less whatever part of it
/// the account needs to stay at `new_minimum`, so nothing when it grows. Any other lamports are
/// the account's own.
fn removed_rent(held: u64, old_minimum: u64, new_minimum: u64) -> u64 {
    old_minimum
        .saturating_sub(new_minimum)
        .min(held.saturating_sub(new_minimum))
}

/// Resizes `target` and settles the rent with `payer`. Never inlined, so every account type and
/// both directions share one copy.
#[inline(never)]
fn resize_and_settle(
    mut target: CpiHandleMut<'_>,
    payer: CpiHandleMut<'_>,
    new_space: usize,
) -> Result<()> {
    let target_info = target.info;
    let rent = <Rent as Sysvar>::get()?;
    let new_minimum = minimum_balance_under(&rent, new_space)?;
    let old_minimum = minimum_balance_under(&rent, target_info.data_len()?)?;
    let held = target_info.lamports()?;
    if held < new_minimum {
        crate::system_program::transfer(payer, target.reborrow(), new_minimum - held)?;
    } else {
        let refund = removed_rent(held, old_minimum, new_minimum);
        if refund > 0 {
            payer.info.add_lamports(refund)?;
            target_info.sub_lamports(refund)?;
        }
    }
    target.resize(new_space)
}

/// Grows `target` to `new_space`, with `payer` paying any missing rent. Does nothing when
/// `target` is already that long or longer.
pub fn grow_with_rent<T, P>(target: &mut T, payer: &mut P, new_space: usize) -> Result<()>
where
    T: ToUncheckedAccount + for<'a> ToCpiHandleMut<'a>,
    P: for<'a> ToCpiHandleMut<'a>,
{
    if target.to_unchecked_account().data_len()? >= new_space {
        return Ok(());
    }
    resize_and_settle(
        target.to_cpi_handle_mut(),
        payer.to_cpi_handle_mut(),
        new_space,
    )
}

/// Shrinks `target` to `new_space` and refunds `payer` the rent of the removed bytes only. Does
/// nothing when `target` is already that short or shorter.
///
/// The refund moves lamports without a CPI, so a later CPI fails unless it is given both accounts.
pub fn shrink_with_rent<T, P>(target: &mut T, payer: &mut P, new_space: usize) -> Result<()>
where
    T: ToUncheckedAccount + for<'a> ToCpiHandleMut<'a>,
    P: for<'a> ToCpiHandleMut<'a>,
{
    if target.to_unchecked_account().data_len()? <= new_space {
        return Ok(());
    }
    resize_and_settle(
        target.to_cpi_handle_mut(),
        payer.to_cpi_handle_mut(),
        new_space,
    )
}

/// Resizes `target` to `new_space` through [`grow_with_rent`] or [`shrink_with_rent`].
pub fn resize_with_rent<T, P>(target: &mut T, payer: &mut P, new_space: usize) -> Result<()>
where
    T: ToUncheckedAccount + for<'a> ToCpiHandleMut<'a>,
    P: for<'a> ToCpiHandleMut<'a>,
{
    grow_with_rent(target, payer, new_space)?;
    shrink_with_rent(target, payer, new_space)
}

#[cfg(kani)]
#[path = "../kani/realloc.rs"]
mod kani_proofs;

#[cfg(test)]
#[path = "../tests/unit/realloc.rs"]
mod tests;
