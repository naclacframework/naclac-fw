//! Unit tests for `src/cpi/stable.rs`.

use {
    super::*,
    alloc::vec,
    core::mem::{align_of, offset_of, size_of},
    solana_instruction::{AccountMeta, Instruction},
    solana_stable_layout::stable_instruction::StableInstruction as Official,
};

fn bytes_of<T>(value: &T) -> &[u8] {
    unsafe { core::slice::from_raw_parts(value as *const T as *const u8, size_of::<T>()) }
}

#[test]
fn layouts_match_the_sdk() {
    assert_eq!(size_of::<StableInstruction<'_>>(), size_of::<Official>());
    assert_eq!(align_of::<StableInstruction<'_>>(), align_of::<Official>());
    assert_eq!(
        offset_of!(StableInstruction<'_>, accounts),
        offset_of!(Official, accounts)
    );
    assert_eq!(
        offset_of!(StableInstruction<'_>, data),
        offset_of!(Official, data)
    );
    assert_eq!(
        offset_of!(StableInstruction<'_>, program_id),
        offset_of!(Official, program_id)
    );

    assert_eq!(size_of::<StableAccountMeta>(), size_of::<AccountMeta>());
    assert_eq!(align_of::<StableAccountMeta>(), align_of::<AccountMeta>());
    assert_eq!(
        offset_of!(StableAccountMeta, pubkey),
        offset_of!(AccountMeta, pubkey)
    );
    assert_eq!(
        offset_of!(StableAccountMeta, is_signer),
        offset_of!(AccountMeta, is_signer)
    );
    assert_eq!(
        offset_of!(StableAccountMeta, is_writable),
        offset_of!(AccountMeta, is_writable)
    );
}

#[test]
fn encoding_matches_the_sdk_for_the_same_instruction() {
    let program_id = solana_address::Address::new_from_array([7; 32]);
    let first = solana_address::Address::new_from_array([9; 32]);
    let second = solana_address::Address::new_from_array([5; 32]);
    let data = [1u8, 2, 3, 4, 5];

    let official = Official::from(Instruction {
        program_id,
        accounts: vec![
            AccountMeta {
                pubkey: first,
                is_signer: true,
                is_writable: false,
            },
            AccountMeta {
                pubkey: second,
                is_signer: false,
                is_writable: true,
            },
        ],
        data: data.to_vec(),
    });

    let accounts = [
        StableAccountMeta {
            pubkey: first,
            is_signer: true,
            is_writable: false,
        },
        StableAccountMeta {
            pubkey: second,
            is_signer: false,
            is_writable: true,
        },
    ];
    let ours = StableInstruction::new(program_id, &accounts, &data);

    assert_eq!(ours.accounts.len, official.accounts.len);
    assert_eq!(ours.data.len, official.data.len);
    assert_eq!(bytes_of(&ours.program_id), bytes_of(&official.program_id));

    let official_metas = unsafe {
        core::slice::from_raw_parts(
            official.accounts.addr as *const AccountMeta,
            official.accounts.len as usize,
        )
    };
    for (mine, theirs) in accounts.iter().zip(official_metas) {
        assert_eq!(bytes_of(mine), bytes_of(theirs));
    }
    let official_data = unsafe {
        core::slice::from_raw_parts(
            official.data.addr as *const u8,
            official.data.len as usize,
        )
    };
    assert_eq!(official_data, data);
}

#[test]
fn from_instruction_encodes_like_the_sdk() {
    let instruction = Instruction {
        program_id: solana_address::Address::new_from_array([3; 32]),
        accounts: vec![
            AccountMeta {
                pubkey: solana_address::Address::new_from_array([4; 32]),
                is_signer: true,
                is_writable: true,
            },
            AccountMeta {
                pubkey: solana_address::Address::new_from_array([6; 32]),
                is_signer: false,
                is_writable: false,
            },
        ],
        data: vec![9, 8, 7],
    };
    let official = Official::from(instruction.clone());
    let ours = StableInstruction::from_instruction(&instruction);

    assert_eq!(ours.accounts.len, official.accounts.len);
    assert_eq!(ours.data.len, official.data.len);
    assert_eq!(bytes_of(&ours.program_id), bytes_of(&official.program_id));

    let meta_bytes = official.accounts.len as usize * size_of::<AccountMeta>();
    let our_metas =
        unsafe { core::slice::from_raw_parts(ours.accounts.addr as *const u8, meta_bytes) };
    let official_metas = unsafe {
        core::slice::from_raw_parts(official.accounts.addr as *const u8, meta_bytes)
    };
    assert_eq!(our_metas, official_metas);

    let our_data = unsafe {
        core::slice::from_raw_parts(ours.data.addr as *const u8, ours.data.len as usize)
    };
    let official_data = unsafe {
        core::slice::from_raw_parts(
            official.data.addr as *const u8,
            official.data.len as usize,
        )
    };
    assert_eq!(our_data, official_data);
}
