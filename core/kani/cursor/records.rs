//! Kani proofs for `src/cursor/records.rs`, over records laid out as the loader writes them.

use {super::*, core::mem::MaybeUninit};

const MAX_DATA: usize = 16;

#[repr(C)]
struct Record {
    account: RuntimeAccount,
    tail: MaybeUninit<[u8; ROOM_TO_GROW + MAX_DATA + size_of::<u64>()]>,
}

/// An unborrowed account with any flags.
fn any_account() -> RuntimeAccount {
    RuntimeAccount {
        borrow_state: NON_DUP_MARKER,
        is_signer: kani::any::<bool>() as u8,
        is_writable: kani::any::<bool>() as u8,
        executable: kani::any::<bool>() as u8,
        ..Default::default()
    }
}

/// The record after an account starts at the first aligned address past its data, the room to
/// grow and the rent epoch.
#[kani::proof]
fn prove_the_next_record_is_the_next_aligned_address() {
    let mut record = Record {
        account: any_account(),
        tail: MaybeUninit::uninit(),
    };
    let data_len: usize = kani::any();
    kani::assume(data_len <= MAX_DATA);
    record.account.data_len = data_len as u64;
    let start = &mut record as *mut Record as *mut u8;
    // SAFETY: `record` has room for the data length it states.
    let next = unsafe { next_record(start as *mut RuntimeAccount) };
    let unpadded = size_of::<u64>() + STATIC_ACCOUNT_DATA + data_len;
    assert!(next == start.wrapping_add(unpadded.next_multiple_of(BPF_ALIGN_OF_U128)));
}

const INPUT_DATA: usize = 5;
const INPUT_UNPADDED: usize = ROOM_TO_GROW + INPUT_DATA + size_of::<u64>();
const INPUT_TAIL: usize = INPUT_UNPADDED.next_multiple_of(BPF_ALIGN_OF_U128);

/// A full record of `INPUT_DATA` bytes of data, a duplicate of it, and the instruction after them.
#[repr(C)]
struct Input {
    num_accounts: u64,
    account: RuntimeAccount,
    tail: MaybeUninit<[u8; INPUT_TAIL]>,
    duplicate: u64,
    ix_data_len: u64,
    ix_data: [u8; 4],
    program_id: [u8; 32],
}

/// `parse_ix_context` finds the instruction data and the program id behind a full record and a
/// duplicate one, whatever the account's flags are.
#[kani::proof]
#[kani::unwind(3)]
fn prove_the_instruction_is_found_behind_the_accounts() {
    let mut account = any_account();
    account.data_len = INPUT_DATA as u64;
    let mut input = Input {
        num_accounts: 2,
        account,
        tail: MaybeUninit::uninit(),
        duplicate: 0,
        ix_data_len: 4,
        ix_data: kani::any(),
        program_id: [7; 32],
    };
    let start = &mut input as *mut Input as *mut u8;
    // SAFETY: `input` is laid out as the loader's buffer for two accounts, and none is borrowed.
    let (program_id, ix_data) = unsafe { parse_ix_context(start, 2) };
    assert!(ix_data.len() == 4);
    assert!(ix_data.as_ptr() == input.ix_data.as_ptr());
    assert!(program_id as *const pinocchio::Address as *const u8 == input.program_id.as_ptr());
}
