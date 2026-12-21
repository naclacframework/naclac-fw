//! Unit tests for `src/cpi/sdk.rs`.

use {super::*, alloc::vec, solana_instruction::AccountMeta, solana_program_error::ProgramError};

fn key(byte: u8) -> Address {
    Address::new_from_array([byte; 32])
}

fn instruction(metas: &[(u8, bool)]) -> Instruction {
    Instruction {
        program_id: key(0xEE),
        accounts: metas
            .iter()
            .map(|&(byte, is_writable)| AccountMeta {
                pubkey: key(byte),
                is_signer: false,
                is_writable,
            })
            .collect(),
        data: vec![1, 2, 3],
    }
}

fn both(instruction: &Instruction, infos: &[AccountInfo]) -> ProgramResult {
    let ours = invoke_signed(instruction, infos, &[]);
    let stock = solana_cpi::invoke_signed(instruction, infos, &[]);
    assert!(ours == stock);
    ours
}

#[test]
fn borrow_checks_match_solana_cpi() {
    let (k1, k2, owner) = (key(1), key(2), key(0xAA));
    let (mut lamports1, mut lamports2) = (10u64, 20u64);
    let (mut data1, mut data2) = ([0u8; 4], [0u8; 4]);
    let first =
        AccountInfo::new(&k1, false, true, &mut lamports1, &mut data1, &owner, false);
    let second =
        AccountInfo::new(&k2, false, false, &mut lamports2, &mut data2, &owner, false);
    let infos = [first.clone(), second.clone()];

    assert!(both(&instruction(&[(1, true), (2, false)]), &infos) == Ok(()));
    assert!(both(&instruction(&[(9, true)]), &infos) == Ok(()));

    {
        let _shared = first.data.borrow();
        assert!(
            both(&instruction(&[(1, true)]), &infos)
                == Err(ProgramError::AccountBorrowFailed)
        );
        assert!(both(&instruction(&[(1, false)]), &infos) == Ok(()));
    }
    {
        let _exclusive = first.lamports.borrow_mut();
        assert!(
            both(&instruction(&[(1, false)]), &infos)
                == Err(ProgramError::AccountBorrowFailed)
        );
    }
    {
        let _exclusive = second.data.borrow_mut();
        assert!(both(&instruction(&[(1, true)]), &infos) == Ok(()));
        assert!(
            both(&instruction(&[(1, true), (2, false)]), &infos)
                == Err(ProgramError::AccountBorrowFailed)
        );
    }
}

#[test]
fn only_the_first_matching_unchecked_account_is_checked() {
    let (k1, owner) = (key(1), key(0xAA));
    let (mut lamports_a, mut lamports_b) = (1u64, 2u64);
    let (mut data_a, mut data_b) = ([0u8; 2], [0u8; 2]);
    let free = AccountInfo::new(
        &k1,
        false,
        true,
        &mut lamports_a,
        &mut data_a,
        &owner,
        false,
    );
    let busy = AccountInfo::new(
        &k1,
        false,
        true,
        &mut lamports_b,
        &mut data_b,
        &owner,
        false,
    );
    let _held = busy.data.borrow_mut();

    assert!(both(&instruction(&[(1, true)]), &[free.clone(), busy.clone()]) == Ok(()));
    assert!(
        both(&instruction(&[(1, true)]), &[busy.clone(), free.clone()])
            == Err(ProgramError::AccountBorrowFailed)
    );
}
