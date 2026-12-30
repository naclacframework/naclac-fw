//! Kani proofs for `src/entrypoint/deserialize.rs`: one record laid out as the loader writes it, and
//! the repeats of the runtime's list. The loop over all the records, with its `Vec`, is too large to
//! model, and the unit tests cover it instead.

use {super::*, crate::cursor::NON_DUP_MARKER};

#[cfg(not(feature = "account-walk"))]
use core::mem::MaybeUninit;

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
/// length is kept for the growth limit, and the record ends at the next aligned offset past the
/// room to grow and the rent epoch.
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
    // SAFETY: `start` is a non-duplicate record, 8-byte aligned, with its data behind it.
    let account = unsafe { read_account(start) };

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
    assert!(record_len(data_len) == unpadded.next_multiple_of(BPF_ALIGN_OF_U128));
    core::mem::forget(account);
}

/// Two repeats behind two accounts, each naming either one, which may be the program id. The ones
/// the list parser records are refused exactly when they are forbidden.
#[cfg(not(feature = "account-walk"))]
#[kani::proof]
#[kani::unwind(34)]
fn prove_the_list_parser_checks_every_repeat() {
    let program_id = Address::new_from_array([7; 32]);
    let owner = Address::new_from_array([5; 32]);
    let is_program: [bool; 2] = kani::any();
    let key = |program: bool| Address::new_from_array(if program { [7; 32] } else { [9; 32] });
    let keys = [key(is_program[0]), key(is_program[1])];
    let (mut first_lamports, mut second_lamports) = (0u64, 0u64);
    let (mut first_data, mut second_data) = ([0u8; 1], [0u8; 1]);

    let mut accounts = [(); 4].map(|_| MaybeUninit::<AccountInfo>::uninit());
    accounts[0].write(AccountInfo::new(
        &keys[0],
        false,
        false,
        &mut first_lamports,
        &mut first_data,
        &owner,
        false,
    ));
    accounts[1].write(AccountInfo::new(
        &keys[1],
        false,
        false,
        &mut second_lamports,
        &mut second_data,
        &owner,
        false,
    ));

    // The parser only compares record addresses here, so a byte stands for each record.
    let mut records = [0u8; 2];
    let first = records.as_mut_ptr();
    // SAFETY: `records` holds two bytes.
    let second = unsafe { first.add(1) };
    let names_second: [bool; 2] = kani::any();
    let entry = |names_second: bool| if names_second { second } else { first };
    let list = [
        first,
        second,
        entry(names_second[0]),
        entry(names_second[1]),
    ];

    let mut duplicates: Option<DuplicateSlots> = None;
    for slot in 2..4 {
        // SAFETY: the list has four entries, and slots `0..slot` are written.
        let found = unsafe {
            write_repeat(
                list.as_ptr(),
                accounts.as_mut_ptr().cast(),
                slot,
                &program_id,
                &mut duplicates,
            )
        };
        assert!(found);
    }

    let mut_mask: [u64; 4] = kani::any();
    let unique_mask: [u64; 4] = kani::any();
    let mut forbidden = false;
    for repeat in 0..2 {
        let named = names_second[repeat] as usize;
        let slot = repeat + 2;
        let mutable = (mut_mask[0] >> slot | mut_mask[0] >> named) & 1 == 1;
        forbidden |= !is_program[named] && (mutable || unique_mask[0] >> slot & 1 == 1);
    }
    let refused = match &duplicates {
        Some(duplicates) => duplicates.check(&mut_mask, &unique_mask).is_err(),
        None => false,
    };
    kani::cover!(refused, "a repeat can be refused");
    kani::cover!(!refused, "repeats can be accepted");
    assert!(refused == forbidden);
}
