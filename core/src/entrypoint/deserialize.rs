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
    solana_account_info::AccountInfo,
    solana_address::Address,
};

#[cfg(not(feature = "account-walk"))]
use crate::cursor::list_start;

#[cfg(feature = "account-walk")]
use crate::cursor::NON_DUP_MARKER;

#[cfg(any(feature = "account-walk", kani, test))]
use solana_account_info::MAX_PERMITTED_DATA_INCREASE;

#[cfg(any(feature = "account-walk", kani, test))]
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
#[cfg(any(feature = "account-walk", kani))]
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

/// Drops the repeats of the program id, which stand for absent optional accounts.
#[cfg(feature = "account-walk")]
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
/// exceeds [`MAX_ACCOUNT_ENTRIES`] or a repeat's entry does not match an earlier one. Excludes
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
        } else {
            let slot = entry.offset_from(list) as usize;
            let slots = accounts.as_mut_ptr();
            // SAFETY: slots `0..slot` are written, and slot 0 is never a repeat.
            if !write_repeat(list, slots, slot, program_id, &mut duplicates) {
                // Leaked, so that no drop code is linked: the exit discards all memory.
                core::mem::forget(accounts);
                return None;
            }
        }
        entry = entry.add(1);
        account = account.add(1);
    }
    // SAFETY: all `num_accounts` slots were written above.
    accounts.set_len(num_accounts);

    Some((
        program_id,
        accounts,
        from_raw_parts(ix_data, instruction_data_len),
        duplicates,
    ))
}

/// Writes the account of the repeat in `slot`, sharing the lamports and data of its first
/// occurrence, and records the pair unless the account is the program id, which stands for an
/// absent optional account. Returns `false` where no earlier entry matches.
///
/// # Safety
///
/// `list` must hold an entry for `slot` and every slot before it, and `accounts` must have room
/// for as many, with slots `0..slot` written.
#[cfg(not(feature = "account-walk"))]
#[cold]
#[inline(never)]
unsafe fn write_repeat(
    list: *const *mut u8,
    accounts: *mut AccountInfo<'_>,
    slot: usize,
    program_id: &Address,
    duplicates: &mut Option<DuplicateSlots>,
) -> bool {
    let record = *list.add(slot);
    let mut earlier = 0usize;
    // Ends at `slot` at the latest, whose entry is `record`.
    while *list.add(earlier) != record {
        earlier = earlier.wrapping_add(1);
    }
    if earlier == slot {
        return false;
    }
    let original = (*accounts.add(earlier)).clone();
    if original.key != program_id {
        duplicates
            .get_or_insert_with(DuplicateSlots::default)
            .record(slot as u8, earlier as u8);
    }
    accounts.add(slot).write(original);
    true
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
            let data_len = *(record.add(DATA_LEN) as *const u64) as usize;
            record = record.add(record_len(data_len));
        } else {
            if marker as usize >= slot {
                // Leaked, so that no drop code is linked: the exit discards all memory.
                core::mem::forget(accounts);
                return None;
            }
            // SAFETY: slots `0..slot` are written, and `marker` is one of them.
            let original = (*slots.add(marker as usize)).clone();
            slots.add(slot).write(original);
            duplicates
                .get_or_insert_with(DuplicateSlots::default)
                .record(slot as u8, marker);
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
