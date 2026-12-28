//! Builds `AccountInfo`s from the loader's input buffer through a list of its account records,
//! matching `solana_program_entrypoint::deserialize` field for field without panicking (so integer
//! formatting is not linked into every program).
//!
//! Offsets stay within the loader-written buffer and cannot overflow `usize`.

use {
    crate::{
        cursor::{DuplicateSlots, MAX_ACCOUNT_ENTRIES},
        prelude::Vec,
    },
    core::{
        mem::size_of,
        slice::{from_raw_parts, from_raw_parts_mut},
    },
    solana_account_info::{AccountInfo, MAX_PERMITTED_DATA_INCREASE},
    solana_address::Address,
};

#[cfg(not(feature = "account-walk"))]
use crate::cursor::list_start;

#[cfg(feature = "account-walk")]
use crate::cursor::NON_DUP_MARKER;

const BPF_ALIGN_OF_U128: usize = 8;

/// Where each part of a non-duplicate record starts.
const IS_SIGNER: usize = 1;
const IS_WRITABLE: usize = 2;
const EXECUTABLE: usize = 3;
const ORIGINAL_DATA_LEN: usize = 4;
const KEY: usize = 8;
const OWNER: usize = KEY + size_of::<Address>();
const LAMPORTS: usize = OWNER + size_of::<Address>();
const DATA_LEN: usize = LAMPORTS + size_of::<u64>();
const DATA: usize = DATA_LEN + size_of::<u64>();

/// The bytes a non-duplicate record with `data_len` bytes of data takes: its header, the data, the
/// room to grow and the rent epoch, up to the next aligned record.
#[inline(always)]
fn record_len(data_len: usize) -> usize {
    let unpadded = (DATA + MAX_PERMITTED_DATA_INCREASE + size_of::<u64>()).wrapping_add(data_len);
    unpadded.wrapping_add(unpadded.wrapping_neg() & (BPF_ALIGN_OF_U128 - 1))
}

/// Reads one account, and keeps its original data length for the reallocation limit checks.
///
/// # Safety
///
/// `record` must be a non-duplicate record in an 8-byte-aligned input buffer.
#[inline(always)]
unsafe fn read_account<'a>(record: *mut u8) -> AccountInfo<'a> {
    let data_len = *(record.add(DATA_LEN) as *const u64) as usize;
    *(record.add(ORIGINAL_DATA_LEN) as *mut u32) = data_len as u32;

    AccountInfo::new(
        &*(record.add(KEY) as *const Address),
        *record.add(IS_SIGNER) != 0,
        *record.add(IS_WRITABLE) != 0,
        &mut *(record.add(LAMPORTS) as *mut u64),
        from_raw_parts_mut(record.add(DATA), data_len),
        &*(record.add(OWNER) as *const Address),
        *record.add(EXECUTABLE) != 0,
    )
}

/// Program id, accounts, instruction data, and non-sentinel duplicate slots.
pub type Deserialized<'a> = (
    &'a Address,
    Vec<AccountInfo<'a>>,
    &'a [u8],
    Option<DuplicateSlots>,
);

/// Parses the accounts, instruction data and program id, returning `None` if the account count
/// exceeds [`MAX_ACCOUNT_ENTRIES`] or a duplicate marker does not name an earlier slot. Excludes
/// program-id sentinel repeats.
///
/// The accounts are found through the runtime's list (SIMD-0449). With the `account-walk` feature
/// the list is built here from the records instead, and `ix_data` is not read.
///
/// # Safety
///
/// `input` must be the loader's 8-byte-aligned entrypoint buffer, exclusively owned for `'a`.
/// Without `account-walk`, `ix_data` must be the pointer the loader passed in `r2` (SIMD-0321) on
/// a cluster with SIMD-0449 active.
pub unsafe fn deserialize<'a>(input: *mut u8, ix_data: *const u8) -> Option<Deserialized<'a>> {
    let num_accounts = *(input as *const u64) as usize;
    if num_accounts > MAX_ACCOUNT_ENTRIES {
        return None;
    }
    #[cfg(not(feature = "account-walk"))]
    {
        let instruction_data_len = *(ix_data.sub(size_of::<u64>()) as *const u64) as usize;
        let program_id = ix_data.add(instruction_data_len);
        parse(
            list_start(program_id),
            num_accounts,
            from_raw_parts(ix_data, instruction_data_len),
            &*(program_id as *const Address),
        )
    }
    #[cfg(feature = "account-walk")]
    {
        let _ = ix_data;
        let mut records: Vec<*mut u8> = Vec::with_capacity(num_accounts);
        let mut record = input.add(size_of::<u64>());
        for slot in 0..num_accounts {
            let dup_info = *record;
            if dup_info == NON_DUP_MARKER {
                records.push(record);
                record = record.add(record_len(*(record.add(DATA_LEN) as *const u64) as usize));
            } else {
                if dup_info as usize >= slot {
                    return None;
                }
                // SAFETY: `dup_info < slot`, and `records` holds `slot` entries.
                let original = *records.as_ptr().add(dup_info as usize);
                records.push(original);
                record = record.add(size_of::<u64>());
            }
        }
        let instruction_data_len = *(record as *const u64) as usize;
        let ix_data = record.add(size_of::<u64>());
        parse(
            records.as_ptr(),
            num_accounts,
            from_raw_parts(ix_data, instruction_data_len),
            &*(ix_data.add(instruction_data_len) as *const Address),
        )
    }
}

/// Builds the accounts of the `num_accounts` entries of `list`. A repeat's entry is the address of
/// its first record, and the records are in order, so an entry is a first occurrence exactly when
/// it is above every earlier one.
///
/// # Safety
///
/// `list` must hold the input buffer's account list, `num_accounts` must be its account count and
/// at most [`MAX_ACCOUNT_ENTRIES`], and the buffer must be exclusively owned for `'a`.
unsafe fn parse<'a>(
    list: *const *mut u8,
    num_accounts: usize,
    instruction_data: &'a [u8],
    program_id: &'a Address,
) -> Option<Deserialized<'a>> {
    let mut duplicates: Option<DuplicateSlots> = None;
    let mut accounts: Vec<AccountInfo<'a>> = Vec::with_capacity(num_accounts);
    let slots = accounts.as_mut_ptr();
    // The record of the last first occurrence, which is the highest so far, and its slot.
    let mut last: *mut u8 = core::ptr::null_mut();
    let mut last_slot = 0;
    for i in 0..num_accounts {
        let record = *list.add(i);
        if record.addr() > last.addr() {
            // SAFETY: `i < num_accounts <= capacity`, and slot `i` is unwritten.
            slots.add(i).write(read_account(record));
            last = record;
            last_slot = i;
        } else {
            // The records between the last first occurrence and this one are all repeats, eight
            // bytes each, and a repeat's record starts with its earlier slot.
            let data_len = *(last.add(DATA_LEN) as *const u64) as usize;
            let repeats_before = i - last_slot - 1;
            let dup_info = *last.add(record_len(data_len) + repeats_before * size_of::<u64>());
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
