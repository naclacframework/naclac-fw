//! Parses the loader's input buffer into `AccountInfo`s, matching
//! `solana_program_entrypoint::deserialize` field for field without panicking (so integer
//! formatting is not linked into every program).
//!
//! Offsets stay within the loader-written buffer and cannot overflow `usize`.

use {
    crate::{
        cursor::{DuplicateSlots, MAX_ACCOUNT_ENTRIES, NON_DUP_MARKER},
        prelude::Vec,
    },
    core::{
        mem::size_of,
        slice::{from_raw_parts, from_raw_parts_mut},
    },
    solana_account_info::{AccountInfo, MAX_PERMITTED_DATA_INCREASE},
    solana_address::Address,
};

const BPF_ALIGN_OF_U128: usize = 8;

/// # Safety
///
/// `input + offset` must follow a non-dup marker in an 8-byte-aligned input buffer.
#[inline(always)]
unsafe fn deserialize_unchecked_account<'a>(
    input: *mut u8,
    mut offset: usize,
) -> (AccountInfo<'a>, usize) {
    let is_signer = *(input.add(offset) as *const u8) != 0;
    offset = offset.wrapping_add(size_of::<u8>());

    let is_writable = *(input.add(offset) as *const u8) != 0;
    offset = offset.wrapping_add(size_of::<u8>());

    let executable = *(input.add(offset) as *const u8) != 0;
    offset = offset.wrapping_add(size_of::<u8>());

    // Save original data length in the 4 padding bytes for reallocation limit checks.
    let original_data_len_offset = offset;
    offset = offset.wrapping_add(size_of::<u32>());

    let key: &Address = &*(input.add(offset) as *const Address);
    offset = offset.wrapping_add(size_of::<Address>());

    let owner: &Address = &*(input.add(offset) as *const Address);
    offset = offset.wrapping_add(size_of::<Address>());

    let lamports = &mut *(input.add(offset) as *mut u64);
    offset = offset.wrapping_add(size_of::<u64>());

    let data_len = *(input.add(offset) as *const u64) as usize;
    offset = offset.wrapping_add(size_of::<u64>());

    *(input.add(original_data_len_offset) as *mut u32) = data_len as u32;

    let data = from_raw_parts_mut(input.add(offset), data_len);
    offset = offset
        .wrapping_add(data_len)
        .wrapping_add(MAX_PERMITTED_DATA_INCREASE)
        .wrapping_add(size_of::<u64>());
    offset = offset.wrapping_add(offset.wrapping_neg() & (BPF_ALIGN_OF_U128 - 1));

    (
        AccountInfo::new(
            key,
            is_signer,
            is_writable,
            lamports,
            data,
            owner,
            executable,
        ),
        offset,
    )
}

/// Program id, accounts, instruction data, and non-sentinel duplicate slots.
pub type Deserialized<'a> = (
    &'a Address,
    Vec<AccountInfo<'a>>,
    &'a [u8],
    Option<DuplicateSlots>,
);

/// Parses `input`, returning `None` if the account count exceeds [`MAX_ACCOUNT_ENTRIES`] or a
/// duplicate marker does not name an earlier slot. Excludes program-id sentinel repeats.
///
/// # Safety
///
/// `input` must be the loader's 8-byte-aligned entrypoint buffer, exclusively owned for `'a`.
pub unsafe fn deserialize<'a>(input: *mut u8) -> Option<Deserialized<'a>> {
    let num_accounts = *(input as *const u64) as usize;
    if num_accounts > MAX_ACCOUNT_ENTRIES {
        return None;
    }
    let mut offset = size_of::<u64>();

    let mut duplicates: Option<DuplicateSlots> = None;
    let mut accounts: Vec<AccountInfo<'a>> = Vec::with_capacity(num_accounts);
    let slots = accounts.as_mut_ptr();
    for i in 0..num_accounts {
        let dup_info = *(input.add(offset) as *const u8);
        offset = offset.wrapping_add(size_of::<u8>());
        if dup_info == NON_DUP_MARKER {
            let (unchecked_account, new_offset) = deserialize_unchecked_account(input, offset);
            offset = new_offset;
            // SAFETY: `i < num_accounts <= capacity`, and slot `i` is unwritten.
            slots.add(i).write(unchecked_account);
        } else {
            offset = offset.wrapping_add(7);
            if dup_info as usize >= i {
                // SAFETY: `0..i` are initialized; leak because memory is discarded on exit.
                accounts.set_len(i);
                core::mem::forget(accounts);
                return None;
            }
            // SAFETY: `dup_info < i`, so that slot is written; `i` is unwritten.
            let original = (*slots.add(dup_info as usize)).clone();
            slots.add(i).write(original);
            duplicates
                .get_or_insert_with(DuplicateSlots::default)
                .record(i as u8, dup_info);
        }
    }
    // SAFETY: all `num_accounts` slots were written above.
    accounts.set_len(num_accounts);

    let instruction_data_len = *(input.add(offset) as *const u64) as usize;
    offset = offset.wrapping_add(size_of::<u64>());
    let instruction_data = from_raw_parts(input.add(offset), instruction_data_len);
    offset = offset.wrapping_add(instruction_data_len);

    let program_id: &Address = &*(input.add(offset) as *const Address);

    if let Some(repeats) = &mut duplicates {
        for (slot, account) in accounts.iter().enumerate() {
            if repeats.involves(slot as u8) && account.key == program_id {
                repeats.forget(slot as u8);
            }
        }
        if repeats.is_empty() {
            duplicates = None;
        }
    }

    Some((program_id, accounts, instruction_data, duplicates))
}

#[cfg(test)]
#[path = "../../tests/unit/entrypoint/deserialize.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/entrypoint/deserialize.rs"]
mod kani_proofs;
