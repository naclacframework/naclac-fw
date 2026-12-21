//! `solana_cpi` 3.1.0-compatible API over SDK `AccountInfo`.

use {
    super::stable::{check_borrows, invoke_signed_raw, StableInstruction},
    crate::prelude::Vec,
    solana_account_info::AccountInfo,
    solana_address::Address,
    solana_instruction::Instruction,
    solana_program_error::ProgramResult,
};

/// [`invoke_signed`] with no signer seeds.
pub fn invoke(instruction: &Instruction, unchecked_accounts: &[AccountInfo]) -> ProgramResult {
    invoke_signed(instruction, unchecked_accounts, &[])
}

/// [`invoke_signed_unchecked`] with no signer seeds.
pub fn invoke_unchecked(
    instruction: &Instruction,
    unchecked_accounts: &[AccountInfo],
) -> ProgramResult {
    invoke_signed_unchecked(instruction, unchecked_accounts, &[])
}

/// Checks `RefCell` borrows per account meta (released before invoking), then invokes.
pub fn invoke_signed(
    instruction: &Instruction,
    unchecked_accounts: &[AccountInfo],
    signers_seeds: &[&[&[u8]]],
) -> ProgramResult {
    check_borrows(
        instruction
            .accounts
            .iter()
            .map(|account_meta| (&account_meta.pubkey, account_meta.is_writable)),
        unchecked_accounts,
    )?;

    invoke_signed_unchecked(instruction, unchecked_accounts, signers_seeds)
}

/// Invokes without borrow checks; caller must avoid aliased mutable borrows.
pub fn invoke_signed_unchecked(
    instruction: &Instruction,
    unchecked_accounts: &[AccountInfo],
    signers_seeds: &[&[&[u8]]],
) -> ProgramResult {
    invoke_signed_raw(
        &StableInstruction::from_instruction(instruction),
        unchecked_accounts,
        signers_seeds,
    )
}

/// The largest return data the runtime accepts.
pub const MAX_RETURN_DATA: usize = 1024;

/// Sets the current instruction's return data. Off-chain this does nothing.
pub fn set_return_data(data: &[u8]) {
    #[cfg(target_os = "solana")]
    unsafe {
        solana_define_syscall::definitions::sol_set_return_data(
            data.as_ptr(),
            data.len() as u64,
        )
    };
    #[cfg(not(target_os = "solana"))]
    let _ = data;
}

/// Returns the last return data (capped at [`MAX_RETURN_DATA`]), or `None` if empty/off-chain.
pub fn get_return_data() -> Option<(Address, Vec<u8>)> {
    #[cfg(target_os = "solana")]
    {
        let mut buf = [0u8; MAX_RETURN_DATA];
        let mut program_id = Address::default();

        let size = unsafe {
            solana_define_syscall::definitions::sol_get_return_data(
                buf.as_mut_ptr(),
                buf.len() as u64,
                &mut program_id as *mut _ as *mut u8,
            )
        };

        if size == 0 {
            None
        } else {
            let size = core::cmp::min(size as usize, MAX_RETURN_DATA);
            Some((program_id, buf[..size].to_vec()))
        }
    }

    #[cfg(not(target_os = "solana"))]
    None
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/sdk.rs"]
mod tests;
