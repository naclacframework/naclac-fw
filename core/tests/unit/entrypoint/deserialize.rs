//! Unit tests for `src/entrypoint/deserialize.rs`.

use {
    super::*,
    crate::cursor::NON_DUP_MARKER,
    alloc::{rc::Rc, vec},
};

enum Record {
    Account {
        key: u8,
        owner: u8,
        signer: bool,
        writable: bool,
        executable: bool,
        lamports: u64,
        data: &'static [u8],
    },
    Duplicate(u8),
}

fn account(key: u8, signer: bool, writable: bool, lamports: u64, data: &'static [u8]) -> Record {
    Record::Account {
        key,
        owner: 0xA0u8.wrapping_add(key),
        signer,
        writable,
        executable: key % 2 == 1,
        lamports,
        data,
    }
}

/// The loader's buffer for some records, with room behind it for the runtime's list.
struct Input {
    words: Vec<u64>,
    /// The offset of each slot's record; a repeat's is that of the record it names.
    records: Vec<usize>,
    list: usize,
    ix_data: usize,
}

impl Input {
    /// The entrypoint's two pointers, with the list filled in for this buffer.
    fn pointers(&mut self) -> (*mut u8, *const u8) {
        let base = self.words.as_mut_ptr() as *mut u8;
        for (slot, &record) in self.records.iter().enumerate() {
            // SAFETY: the list and every record are inside `words`.
            unsafe {
                let entry = base.add(self.list + slot * size_of::<u64>());
                entry.cast::<*mut u8>().write(base.add(record));
            }
        }
        // SAFETY: the instruction data is inside `words`.
        (base, unsafe { base.add(self.ix_data) })
    }

    fn parse(&mut self) -> Option<Deserialized<'_>> {
        let (input, ix_data) = self.pointers();
        // SAFETY: `words` is laid out as the loader's buffer.
        unsafe { deserialize(input, ix_data) }
    }
}

fn serialize(records: &[Record], instruction_data: &[u8], program_id: u8) -> Input {
    let mut buf: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    buf.extend_from_slice(&(records.len() as u64).to_le_bytes());
    for record in records {
        match record {
            Record::Duplicate(index) => {
                offsets.push(offsets.get(*index as usize).copied().unwrap_or(8));
                buf.push(*index);
                buf.extend_from_slice(&[0u8; 7]);
            }
            Record::Account {
                key,
                owner,
                signer,
                writable,
                executable,
                lamports,
                data,
            } => {
                offsets.push(buf.len());
                buf.push(NON_DUP_MARKER);
                buf.push(*signer as u8);
                buf.push(*writable as u8);
                buf.push(*executable as u8);
                buf.extend_from_slice(&[0u8; 4]);
                buf.extend_from_slice(&[*key; 32]);
                buf.extend_from_slice(&[*owner; 32]);
                buf.extend_from_slice(&lamports.to_le_bytes());
                buf.extend_from_slice(&(data.len() as u64).to_le_bytes());
                buf.extend_from_slice(data);
                buf.extend_from_slice(&vec![0u8; MAX_PERMITTED_DATA_INCREASE]);
                while !buf.len().is_multiple_of(BPF_ALIGN_OF_U128) {
                    buf.push(0);
                }
                buf.extend_from_slice(&0u64.to_le_bytes());
            }
        }
    }
    buf.extend_from_slice(&(instruction_data.len() as u64).to_le_bytes());
    let ix_data = buf.len();
    buf.extend_from_slice(instruction_data);
    buf.extend_from_slice(&[program_id; 32]);
    buf.resize(buf.len().next_multiple_of(BPF_ALIGN_OF_U128), 0);
    let list = buf.len();
    buf.resize(list + records.len() * size_of::<u64>(), 0);

    let mut words = vec![0u64; buf.len().div_ceil(8)];
    // SAFETY: `words` holds at least `buf.len()` bytes and cannot overlap `buf`.
    unsafe {
        core::ptr::copy_nonoverlapping(buf.as_ptr(), words.as_mut_ptr() as *mut u8, buf.len());
    }
    Input {
        words,
        records: offsets,
        list,
        ix_data,
    }
}

type Summary = (Vec<u8>, Vec<u8>, bool, bool, bool, u64, Vec<u8>);

fn summarize(info: &AccountInfo<'_>) -> Summary {
    (
        info.key.to_bytes().to_vec(),
        info.owner.to_bytes().to_vec(),
        info.is_signer,
        info.is_writable,
        info.executable,
        **info.lamports.borrow(),
        info.data.borrow().to_vec(),
    )
}

#[test]
fn matches_the_stock_deserializer_including_duplicates() {
    let records = [
        account(1, true, true, 500, b"hello"),
        account(2, false, false, 7, b""),
        Record::Duplicate(0),
        account(4, false, true, u64::MAX, &[0xFF; 33]),
        Record::Duplicate(1),
    ];
    let mut ours_input = serialize(&records, &[1, 2, 3, 4, 5], 0x77);
    let mut stock_input = ours_input.words.clone();
    let before_the_list = ours_input.list / size_of::<u64>();

    let (our_program, our_accounts, our_data, _) = ours_input.parse().unwrap();
    let (stock_program, stock_accounts, stock_data) =
        unsafe { solana_program_entrypoint::deserialize(stock_input.as_mut_ptr() as *mut u8) };

    assert!(our_program.to_bytes() == stock_program.to_bytes());
    assert!(our_data == stock_data);
    assert!(our_accounts.len() == stock_accounts.len());
    for (ours, stock) in our_accounts.iter().zip(stock_accounts.iter()) {
        assert!(summarize(ours) == summarize(stock));
    }
    assert!(Rc::ptr_eq(
        &our_accounts[2].lamports,
        &our_accounts[0].lamports
    ));
    assert!(Rc::ptr_eq(&our_accounts[4].data, &our_accounts[1].data));
    drop(our_accounts);
    assert!(ours_input.words[..before_the_list] == stock_input[..before_the_list]);
}

#[test]
fn parses_an_empty_account_list() {
    let mut input = serialize(&[], &[9], 0x11);
    let (program, accounts, data, duplicates) = input.parse().unwrap();
    assert!(accounts.is_empty());
    assert!(data == [9]);
    assert!(program.to_bytes() == [0x11u8; 32]);
    assert!(duplicates.is_none());
}

fn slot_mask(slots: &[usize]) -> [u64; 4] {
    slots.iter().fold([0u64; 4], |mask, &slot| {
        crate::cursor::mut_mask_set_bit(mask, slot)
    })
}

/// Returns `(involved, repeating)` slot indices reported by `deserialize` for `records`.
fn reported(records: &[Record], program_id: u8) -> (Vec<usize>, Vec<usize>) {
    let mut input = serialize(records, &[], program_id);
    let (_, accounts, _, duplicates) = input.parse().unwrap();
    let Some(duplicates) = duplicates else {
        return (Vec::new(), Vec::new());
    };
    let involved = (0..accounts.len())
        .filter(|&slot| duplicates.check(&slot_mask(&[slot]), &[0; 4]).is_err())
        .collect();
    let repeating = (0..accounts.len())
        .filter(|&slot| duplicates.check(&[0; 4], &slot_mask(&[slot])).is_err())
        .collect();
    (involved, repeating)
}

/// Reference pairwise pointer comparison matching the repeat contract of `deserialize`.
fn by_pointer_comparison(
    accounts: &[AccountInfo<'_>],
    program_id: &Address,
) -> (Vec<usize>, Vec<usize>) {
    let (mut involved, mut repeating) = (Vec::new(), Vec::new());
    for i in 0..accounts.len() {
        for j in 0..i {
            if core::ptr::eq(accounts[i].key, accounts[j].key) && accounts[i].key != program_id {
                for slot in [i, j] {
                    if !involved.contains(&slot) {
                        involved.push(slot);
                    }
                }
                if !repeating.contains(&i) {
                    repeating.push(i);
                }
            }
        }
    }
    involved.sort_unstable();
    repeating.sort_unstable();
    (involved, repeating)
}

#[test]
fn no_repeats_are_reported_for_distinct_accounts() {
    let records = [
        account(1, false, false, 0, b""),
        account(2, false, true, 0, b""),
    ];
    assert!(reported(&records, 0x77) == (Vec::new(), Vec::new()));
}

#[test]
fn a_repeat_involves_both_slots_and_names_the_later_one() {
    let records = [
        account(1, false, false, 0, b""),
        account(2, false, false, 0, b""),
        Record::Duplicate(0),
    ];
    assert!(reported(&records, 0x77) == (vec![0, 2], vec![2]));
}

#[test]
fn an_account_repeated_twice_reports_every_slot_it_occupies() {
    let records = [
        account(1, false, false, 0, b""),
        Record::Duplicate(0),
        account(2, false, false, 0, b""),
        Record::Duplicate(0),
    ];
    assert!(reported(&records, 0x77) == (vec![0, 1, 3], vec![1, 3]));
}

#[test]
fn a_repeat_of_the_program_id_is_not_reported() {
    let records = [
        account(0x77, false, false, 0, b""),
        Record::Duplicate(0),
        account(2, false, false, 0, b""),
    ];
    assert!(reported(&records, 0x77) == (Vec::new(), Vec::new()));
}

#[test]
fn a_program_id_repeat_does_not_hide_another_accounts_repeat() {
    let records = [
        account(0x77, false, false, 0, b""),
        account(2, false, false, 0, b""),
        Record::Duplicate(0),
        Record::Duplicate(1),
    ];
    assert!(reported(&records, 0x77) == (vec![1, 3], vec![3]));
}

#[test]
fn the_report_equals_the_pairwise_pointer_comparison() {
    let layouts: [&[Option<usize>]; 5] = [
        &[None, None, Some(0), None, Some(1), Some(0)],
        &[None, Some(0), Some(0), Some(0)],
        &[None, None, None, Some(2), Some(2)],
        &[None, Some(0), None, Some(2), Some(1)],
        &[None, None, None],
    ];
    for layout in layouts {
        let records: Vec<Record> = layout
            .iter()
            .enumerate()
            .map(|(slot, repeats)| match repeats {
                Some(first) => Record::Duplicate(*first as u8),
                None => account(slot as u8 + 1, false, false, 0, b""),
            })
            .collect();
        let mut input = serialize(&records, &[], 0x77);
        let (program_id, accounts, _, _) = input.parse().unwrap();
        assert!(reported(&records, 0x77) == by_pointer_comparison(&accounts, program_id));
    }
}

#[test]
fn accepts_the_maximum_account_count_and_rejects_one_more() {
    let records: Vec<Record> = (0..MAX_ACCOUNT_ENTRIES)
        .map(|_| account(1, false, false, 0, b""))
        .collect();
    let mut input = serialize(&records, &[], 0);
    let (_, accounts, _, _) = input.parse().unwrap();
    assert!(accounts.len() == MAX_ACCOUNT_ENTRIES);

    for count in [(MAX_ACCOUNT_ENTRIES as u64) + 1, u64::MAX] {
        let mut input = vec![count];
        let input = input.as_mut_ptr() as *mut u8;
        // SAFETY: a refused count is the only thing read.
        assert!(unsafe { deserialize(input, core::ptr::null()) }.is_none());
    }
}

#[test]
fn a_repeat_is_read_behind_records_of_every_data_length() {
    for data in [&b""[..], b"a", b"abcdefg", b"abcdefgh", b"abcdefghi"] {
        let records = [
            account(1, false, false, 0, b""),
            account(2, false, false, 0, data),
            Record::Duplicate(0),
            Record::Duplicate(1),
        ];
        assert!(reported(&records, 0x77) == (vec![0, 1, 2, 3], vec![2, 3]));
    }
}

#[cfg(not(feature = "account-walk"))]
#[test]
fn a_repeat_must_match_an_earlier_entry() {
    let records = [
        account(1, true, true, 1, b""),
        account(2, true, true, 1, b""),
    ];
    let mut input = serialize(&records, &[], 0);
    assert!(input.parse().is_some());
    // The account count, which is before every record.
    input.records[1] = 0;
    assert!(input.parse().is_none());
}

#[cfg(feature = "account-walk")]
#[test]
fn a_second_record_repeats_only_the_first_account() {
    let records = [account(1, true, true, 1, b""), Record::Duplicate(0)];
    let mut input = serialize(&records, &[], 0);
    // Behind the duplicate's eight bytes is the instruction data length.
    let duplicate = (input.ix_data - 2 * size_of::<u64>()) / size_of::<u64>();
    for marker in 0..NON_DUP_MARKER {
        input.words[duplicate] = marker as u64;
        assert!(input.parse().is_some() == (marker == 0));
    }
}
