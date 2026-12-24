//! Kani proofs for `src/entrypoint/deserialize.rs`, over buffers laid out as the loader writes them.
//! No proof here reads past a full record: the room to grow behind its data is too large to model.

use super::*;

const MAX_DATA: usize = 16;

/// The start of a full record, up to the end of its data. Reading the record touches no more.
#[repr(C)]
struct Record {
    marker: u8,
    is_signer: bool,
    is_writable: bool,
    executable: bool,
    original_data_len: [u8; 4],
    key: [u8; 32],
    owner: [u8; 32],
    lamports: u64,
    data_len: u64,
    data: [u8; MAX_DATA],
}

/// Whatever a record holds, each part of the account is read from its own place, the original
/// length is kept for the growth limit, and the next record starts at the next aligned offset
/// past the room to grow and the rent epoch.
#[kani::proof]
fn prove_a_record_is_read_as_the_loader_wrote_it() {
    let data_len: usize = kani::any();
    kani::assume(data_len <= MAX_DATA);
    let mut record = Record {
        marker: NON_DUP_MARKER,
        is_signer: kani::any(),
        is_writable: kani::any(),
        executable: kani::any(),
        original_data_len: [0; 4],
        key: [9; 32],
        owner: [5; 32],
        lamports: kani::any(),
        data_len: data_len as u64,
        data: [0; MAX_DATA],
    };
    let start = &mut record as *mut Record as *mut u8;
    // SAFETY: the offset is the one after the marker of an 8-byte-aligned record.
    let (account, next) = unsafe { deserialize_unchecked_account(start, size_of::<u8>()) };

    assert!(account.is_signer == record.is_signer);
    assert!(account.is_writable == record.is_writable);
    assert!(account.executable == record.executable);
    assert!(account.key as *const Address as *const u8 == record.key.as_ptr());
    assert!(account.owner as *const Address as *const u8 == record.owner.as_ptr());
    assert!(**account.lamports.borrow() == record.lamports);
    assert!(account.data.borrow().as_ptr() == record.data.as_ptr());
    assert!(account.data.borrow().len() == data_len);
    assert!(record.original_data_len == (data_len as u32).to_le_bytes());

    let header = size_of::<Record>() - MAX_DATA;
    let unpadded = header + data_len + MAX_PERMITTED_DATA_INCREASE + size_of::<u64>();
    assert!(next == unpadded.next_multiple_of(BPF_ALIGN_OF_U128));
    core::mem::forget(account);
}

/// A first record that claims to repeat an earlier account is refused, whatever it names.
#[kani::proof]
#[kani::unwind(3)]
fn prove_a_first_record_is_never_a_duplicate() {
    let marker: u8 = kani::any();
    kani::assume(marker != NON_DUP_MARKER);
    let mut input = [1u64, marker as u64];
    // SAFETY: a refused marker is the last thing read, and the buffer holds it.
    let parsed = unsafe { deserialize(input.as_mut_ptr() as *mut u8) };
    assert!(parsed.is_none());
}

/// Every account count above the limit is refused before any record is read.
#[kani::proof]
#[kani::unwind(3)]
fn prove_too_many_accounts_are_refused() {
    let count: u64 = kani::any();
    kani::assume(count > MAX_ACCOUNT_ENTRIES as u64);
    let mut input = [count];
    // SAFETY: a refused count is the last thing read, and the buffer holds it.
    let parsed = unsafe { deserialize(input.as_mut_ptr() as *mut u8) };
    assert!(parsed.is_none());
}
