//! Borrowed `solana_program` CPI ABI layouts, verified byte-for-byte against
//! the SDK's `StableInstruction` and `AccountMeta` in unit tests.

use solana_account_info::AccountInfo;

/// Field order and sizes match `solana_stable_layout::StableVec`.
#[repr(C)]
pub(crate) struct StableVec<T> {
    addr: u64,
    cap: u64,
    len: u64,
    _marker: core::marker::PhantomData<T>,
}

impl<T> StableVec<T> {
    #[inline(always)]
    fn borrowing(slice: &[T]) -> Self {
        Self {
            addr: slice.as_ptr() as u64,
            cap: slice.len() as u64,
            len: slice.len() as u64,
            _marker: core::marker::PhantomData,
        }
    }
}

/// Matches `solana_instruction::AccountMeta`'s `repr(C)` layout.
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) struct StableAccountMeta {
    pub(crate) pubkey: solana_address::Address,
    pub(crate) is_signer: bool,
    pub(crate) is_writable: bool,
}

/// Borrows `accounts` and `data` for `'a` in `solana_stable_layout::StableInstruction` layout.
#[repr(C)]
pub(crate) struct StableInstruction<'a> {
    accounts: StableVec<StableAccountMeta>,
    data: StableVec<u8>,
    program_id: solana_address::Address,
    _borrows: core::marker::PhantomData<&'a ()>,
}

impl<'a> StableInstruction<'a> {
    #[inline(always)]
    pub(crate) fn new(
        program_id: solana_address::Address,
        accounts: &'a [StableAccountMeta],
        data: &'a [u8],
    ) -> Self {
        Self {
            accounts: StableVec::borrowing(accounts),
            data: StableVec::borrowing(data),
            program_id,
            _borrows: core::marker::PhantomData,
        }
    }

    /// Borrows `metas` and `data` directly: `AccountMeta` and `StableAccountMeta` have the
    /// same `repr(C)` layout.
    #[inline(always)]
    pub(crate) fn from_parts(
        program_id: solana_address::Address,
        metas: &'a [solana_instruction::AccountMeta],
        data: &'a [u8],
    ) -> Self {
        Self {
            accounts: StableVec {
                addr: metas.as_ptr() as u64,
                cap: metas.len() as u64,
                len: metas.len() as u64,
                _marker: core::marker::PhantomData,
            },
            data: StableVec::borrowing(data),
            program_id,
            _borrows: core::marker::PhantomData,
        }
    }

    #[inline(always)]
    pub(crate) fn from_instruction(instruction: &'a solana_instruction::Instruction) -> Self {
        Self::from_parts(
            instruction.program_id,
            &instruction.accounts,
            &instruction.data,
        )
    }
}

/// Checks borrows on the first matching `unchecked_accounts` entry per meta.
#[inline(always)]
pub(crate) fn check_borrows<'a>(
    accounts: impl Iterator<Item = (&'a solana_address::Address, bool)>,
    unchecked_accounts: &[AccountInfo<'_>],
) -> solana_program_error::ProgramResult {
    for (key, is_writable) in accounts {
        for unchecked_account in unchecked_accounts.iter() {
            if *key == *unchecked_account.key {
                if is_writable {
                    let _ = unchecked_account.try_borrow_mut_lamports()?;
                    let _ = unchecked_account.try_borrow_mut_data()?;
                } else {
                    let _ = unchecked_account.try_borrow_lamports()?;
                    let _ = unchecked_account.try_borrow_data()?;
                }
                break;
            }
        }
    }
    Ok(())
}

/// Invokes via `sol_invoke_signed_rust` without borrow checks; uses
/// `solana_define_syscall` because SBPF v3 requires syscall stubs.
#[inline(always)]
pub(crate) fn invoke_signed_raw(
    instruction: &StableInstruction<'_>,
    unchecked_accounts: &[AccountInfo<'_>],
    signers_seeds: &[&[&[u8]]],
) -> crate::prelude::Result<()> {
    #[cfg(target_os = "solana")]
    {
        let result = unsafe {
            solana_define_syscall::definitions::sol_invoke_signed_rust(
                instruction as *const StableInstruction<'_> as *const u8,
                unchecked_accounts.as_ptr() as *const u8,
                unchecked_accounts.len() as u64,
                signers_seeds.as_ptr() as *const u8,
                signers_seeds.len() as u64,
            )
        };
        if result != 0 {
            return Err(result.into());
        }
    }
    #[cfg(not(target_os = "solana"))]
    let _ = (instruction, unchecked_accounts, signers_seeds);
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/stable.rs"]
mod tests;
