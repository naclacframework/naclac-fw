//! Kani proofs for `src/entrypoint/deserialize.rs`, over a buffer laid out as the loader writes it.

use {super::*, alloc::rc::Rc, core::mem::MaybeUninit};

const DATA: usize = 5;
const UNPADDED_TAIL: usize = DATA + MAX_PERMITTED_DATA_INCREASE + size_of::<u64>();
const TAIL: usize = UNPADDED_TAIL.next_multiple_of(BPF_ALIGN_OF_U128) - DATA;

/// One full record, a duplicate record, and the instruction after them.
#[repr(C)]
struct Input {
    num_accounts: u64,
    marker: u8,
    is_signer: bool,
    is_writable: bool,
    executable: bool,
    original_data_len: [u8; 4],
    key: [u8; 32],
    owner: [u8; 32],
    lamports: u64,
    data_len: u64,
    data: [u8; DATA],
    tail: MaybeUninit<[u8; TAIL]>,
    duplicate: u64,
    ix_data_len: u64,
    ix_data: [u8; 4],
    program_id: [u8; 32],
}

/// Whatever the flags and the duplicate marker are, the account and the instruction are read from
/// their own places in the buffer, a marker that names no earlier account is refused, and a
/// repeat is reported unless it is of the program id, which marks an absent account.
#[kani::proof]
#[kani::unwind(34)]
fn prove_a_record_and_its_duplicate_are_read_as_the_loader_wrote_them() {
    let marker: u8 = kani::any();
    kani::assume(marker != NON_DUP_MARKER);
    let repeats_program: bool = kani::any();
    let mut input = Input {
        num_accounts: 2,
        marker: NON_DUP_MARKER,
        is_signer: kani::any(),
        is_writable: kani::any(),
        executable: kani::any(),
        original_data_len: [0; 4],
        key: if repeats_program { [7; 32] } else { [9; 32] },
        owner: [5; 32],
        lamports: kani::any(),
        data_len: DATA as u64,
        data: kani::any(),
        tail: MaybeUninit::uninit(),
        duplicate: marker as u64,
        ix_data_len: 4,
        ix_data: kani::any(),
        program_id: [7; 32],
    };
    let start = &mut input as *mut Input as *mut u8;
    // SAFETY: `input` is laid out as the loader's buffer for two accounts.
    let parsed = unsafe { deserialize(start) };

    kani::cover!(parsed.is_some(), "an input can be accepted");
    kani::cover!(parsed.is_none(), "an input can be refused");
    assert!(parsed.is_some() == (marker == 0));
    let Some((program_id, accounts, ix_data, duplicates)) = parsed else {
        return;
    };
    assert!(accounts.len() == 2);
    let account = &accounts[0];
    assert!(account.is_signer == input.is_signer);
    assert!(account.is_writable == input.is_writable);
    assert!(account.executable == input.executable);
    assert!(account.key as *const Address as *const u8 == input.key.as_ptr());
    assert!(account.owner as *const Address as *const u8 == input.owner.as_ptr());
    assert!(**account.lamports.borrow() == input.lamports);
    assert!(account.data.borrow().as_ptr() == input.data.as_ptr());
    assert!(account.data.borrow().len() == DATA);
    assert!(input.original_data_len == (DATA as u32).to_le_bytes());

    assert!(Rc::ptr_eq(&account.data, &accounts[1].data));
    assert!(Rc::ptr_eq(&account.lamports, &accounts[1].lamports));
    assert!(duplicates.is_some() == !repeats_program);

    assert!(ix_data.as_ptr() == input.ix_data.as_ptr());
    assert!(ix_data.len() == 4);
    assert!(program_id as *const Address as *const u8 == input.program_id.as_ptr());
    core::mem::forget(accounts);
}
