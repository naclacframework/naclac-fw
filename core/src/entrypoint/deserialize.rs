//! Builds `AccountInfo`s from the loader's input buffer, matching
//! `solana_program_entrypoint::deserialize` field for field. The accounts are found through the
//! runtime's list of their records or, with the `account-walk` feature, by walking the records.
//!
//! Nothing here may panic, and arithmetic must be `wrapping_*`: programs are built with overflow
//! checks, and one checked operation links its panic message and code into every program. Offsets
//! stay within the loader-written buffer and cannot overflow `usize`.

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
use {crate::cursor::list_start, core::num::NonZeroUsize};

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

/// The start of the record after `record`.
///
/// # Safety
///
/// `record` must be a non-duplicate record in an 8-byte-aligned input buffer.
#[inline(always)]
unsafe fn next_record(record: *mut u8) -> *mut u8 {
    let data_len = *(record.add(DATA_LEN) as *const u64) as usize;
    record.add(record_len(data_len))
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

/// Writes the account of a repeat, sharing the lamports and data of the one in slot `earlier`, and
/// records the pair.
///
/// # Safety
///
/// Every slot of `accounts` before `slot` must be written, `slot` must be in its allocation, and
/// `earlier` must be below `slot`.
#[inline(always)]
unsafe fn write_repeat(
    accounts: *mut AccountInfo<'_>,
    slot: usize,
    earlier: u8,
    duplicates: &mut Option<DuplicateSlots>,
) {
    let original = (*accounts.add(earlier as usize)).clone();
    accounts.add(slot).write(original);
    duplicates
        .get_or_insert_with(DuplicateSlots::default)
        .record(slot as u8, earlier);
}

/// Drops the repeats of the program id, which stand for absent optional accounts.
#[inline(always)]
fn forget_program_repeats(
    duplicates: &mut Option<DuplicateSlots>,
    accounts: &[AccountInfo<'_>],
    program_id: &Address,
) {
    if let Some(repeats) = duplicates {
        for (slot, account) in accounts.iter().enumerate() {
            if repeats.involves(slot as u8) && account.key == program_id {
                repeats.forget(slot as u8);
            }
        }
        if repeats.is_empty() {
            *duplicates = None;
        }
    }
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
/// The accounts are found through the runtime's list (SIMD-0449). A repeat's entry is the address
/// of its first record, and the records are in order, so an entry is a first occurrence exactly
/// when it is above every earlier one.
///
/// # Safety
///
/// `input` must be the loader's 8-byte-aligned entrypoint buffer, exclusively owned for `'a`, and
/// `ix_data` the pointer the loader passed in `r2` (SIMD-0321), on a cluster with SIMD-0449 active.
#[cfg(not(feature = "account-walk"))]
pub unsafe fn deserialize<'a>(input: *mut u8, ix_data: *const u8) -> Option<Deserialized<'a>> {
    let num_accounts = *(input as *const u64) as usize;
    if num_accounts > MAX_ACCOUNT_ENTRIES {
        return None;
    }
    let instruction_data_len = *(ix_data.sub(size_of::<u64>()) as *const u64) as usize;
    let program_id: &Address = &*(ix_data.add(instruction_data_len) as *const Address);

    let mut duplicates: Option<DuplicateSlots> = None;
    let mut accounts: Vec<AccountInfo<'a>> = Vec::with_capacity(num_accounts);
    let list = list_start(ix_data.add(instruction_data_len));
    let end = list.add(num_accounts);
    let mut entry = list;
    let mut account = accounts.as_mut_ptr();
    // The record of the last first occurrence, which is the highest so far.
    let mut last: *mut u8 = core::ptr::null_mut();
    while entry < end {
        let record = *entry;
        if record.addr() > last.addr() {
            // SAFETY: `account` is the slot of `entry`, below the capacity and unwritten.
            account.write(read_account(record));
            last = record;
            entry = entry.add(1);
            account = account.add(1);
        } else {
            let first = entry.offset_from(list) as usize;
            let slots = accounts.as_mut_ptr();
            // SAFETY: slots `0..first` are written, and slot 0 is never a repeat.
            let next = write_repeats(list, slots, first, num_accounts, &mut duplicates)?;
            entry = list.add(next.get());
            account = slots.add(next.get());
        }
    }
    // SAFETY: all `num_accounts` slots were written above.
    accounts.set_len(num_accounts);
    forget_program_repeats(&mut duplicates, &accounts, program_id);

    Some((
        program_id,
        accounts,
        from_raw_parts(ix_data, instruction_data_len),
        duplicates,
    ))
}

/// Writes the run of repeats that starts at slot `first`, and returns the slot after it, or `None`
/// where a marker does not name an earlier slot. The records of a run follow the record of the
/// account before it, eight bytes each, and each starts with its earlier slot.
///
/// # Safety
///
/// `list` must hold `count` entries, `accounts` must have room for as many with slots `0..first`
/// written, and slot `first` must be a repeat and slot `first - 1` a first occurrence.
#[cfg(not(feature = "account-walk"))]
#[cold]
#[inline(never)]
unsafe fn write_repeats(
    list: *const *mut u8,
    accounts: *mut AccountInfo<'_>,
    first: usize,
    count: usize,
    duplicates: &mut Option<DuplicateSlots>,
) -> Option<NonZeroUsize> {
    let last = *list.add(first).sub(1);
    let mut marker = next_record(last);
    let mut slot = first;
    while slot < count && (*list.add(slot)).addr() <= last.addr() {
        let earlier = *marker;
        if earlier as usize >= slot {
            return None;
        }
        write_repeat(accounts, slot, earlier, duplicates);
        marker = marker.add(size_of::<u64>());
        slot = slot.wrapping_add(1);
    }
    NonZeroUsize::new(slot)
}

/// Parses the accounts, instruction data and program id, returning `None` if the account count
/// exceeds [`MAX_ACCOUNT_ENTRIES`] or a duplicate marker does not name an earlier slot. Excludes
/// program-id sentinel repeats.
///
/// The accounts are found by walking their records, so no runtime list is needed and the second
/// argument is not read.
///
/// # Safety
///
/// `input` must be the loader's 8-byte-aligned entrypoint buffer, exclusively owned for `'a`.
#[cfg(feature = "account-walk")]
pub unsafe fn deserialize<'a>(input: *mut u8, _ix_data: *const u8) -> Option<Deserialized<'a>> {
    let num_accounts = *(input as *const u64) as usize;
    if num_accounts > MAX_ACCOUNT_ENTRIES {
        return None;
    }

    let mut duplicates: Option<DuplicateSlots> = None;
    let mut accounts: Vec<AccountInfo<'a>> = Vec::with_capacity(num_accounts);
    let slots = accounts.as_mut_ptr();
    let mut record = input.add(size_of::<u64>());
    for slot in 0..num_accounts {
        let marker = *record;
        if marker == NON_DUP_MARKER {
            // SAFETY: `slot < num_accounts <= capacity`, and it is unwritten.
            slots.add(slot).write(read_account(record));
            record = next_record(record);
        } else {
            if marker as usize >= slot {
                return None;
            }
            // SAFETY: slots `0..slot` are written, and `marker` is one of them.
            write_repeat(slots, slot, marker, &mut duplicates);
            record = record.add(size_of::<u64>());
        }
    }
    // SAFETY: all `num_accounts` slots were written above.
    accounts.set_len(num_accounts);

    let instruction_data_len = *(record as *const u64) as usize;
    let ix_data = record.add(size_of::<u64>());
    let program_id: &Address = &*(ix_data.add(instruction_data_len) as *const Address);
    forget_program_repeats(&mut duplicates, &accounts, program_id);

    Some((
        program_id,
        accounts,
        from_raw_parts(ix_data, instruction_data_len),
        duplicates,
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/entrypoint/deserialize.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/entrypoint/deserialize.rs"]
mod kani_proofs;
