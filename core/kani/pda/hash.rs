//! Kani proofs for `src/pda/hash.rs`.

use super::*;

/// `PdaHashInputs` holds `[seeds..., bump, program_id, domain_tag]` in order.
#[kani::proof]
fn prove_inputs_hold_every_part_in_order() {
    let s0: [u8; 4] = kani::any();
    let s1: [u8; 4] = kani::any();
    let seeds: [&[u8]; 2] = [&s0, &s1];
    let bump: u8 = kani::any();
    let mut bump_byte = bump;
    let program_id = Address::new_from_array(kani::any());

    let mut slots = empty_slots();
    let inputs = PdaHashInputs::new(&mut slots, &seeds, &mut bump_byte, &program_id);
    let inputs = inputs.as_slice();

    assert!(inputs.len() == seeds.len() + 3);
    assert!(core::ptr::eq(inputs[0].as_ptr(), s0.as_ptr()) && inputs[0].len() == s0.len());
    assert!(core::ptr::eq(inputs[1].as_ptr(), s1.as_ptr()) && inputs[1].len() == s1.len());
    assert!(inputs[2].len() == 1 && inputs[2][0] == bump);
    let program_id_bytes = program_id.as_ref();
    assert!(
        core::ptr::eq(inputs[3].as_ptr(), program_id_bytes.as_ptr())
            && inputs[3].len() == program_id_bytes.len()
    );
    assert!(inputs[4].len() == b"ProgramDerivedAddress".len());
}

/// Accepted seed counts fit in `slots` with `seeds.len() + 3` entries.
#[kani::proof]
#[kani::unwind(20)]
fn prove_inputs_never_overflow_the_slots_at_the_seed_limit() {
    let seed_bytes: [u8; 1] = kani::any();
    let seed: &[u8] = &seed_bytes;
    let seed_count: usize = kani::any();
    kani::assume(seed_count < MAX_PDA_SEEDS);
    let seeds_storage = [seed; MAX_PDA_SEEDS];
    let seeds = &seeds_storage[..seed_count];

    let program_id = Address::new_from_array([0u8; 32]);
    let mut slots = empty_slots();
    let mut bump = 0;
    let inputs = PdaHashInputs::new(&mut slots, seeds, &mut bump, &program_id);
    assert!(inputs.as_slice().len() == seed_count + 3);
}

/// `set_bump` changes the bump entry to the new bump and leaves every other entry as it was.
#[kani::proof]
fn prove_set_bump_changes_only_the_bump_entry() {
    let s0: [u8; 4] = kani::any();
    let seeds: [&[u8]; 1] = [&s0];
    let mut first: u8 = kani::any();
    let second: u8 = kani::any();
    let program_id = Address::new_from_array(kani::any());

    let mut slots = empty_slots();
    let mut inputs = PdaHashInputs::new(&mut slots, &seeds, &mut first, &program_id);
    inputs.set_bump(second);
    assert!(inputs.bump() == second);
    let inputs = inputs.as_slice();

    assert!(inputs.len() == 4);
    assert!(core::ptr::eq(inputs[0].as_ptr(), s0.as_ptr()));
    assert!(inputs[1].len() == 1 && inputs[1][0] == second);
    assert!(core::ptr::eq(
        inputs[2].as_ptr(),
        program_id.as_ref().as_ptr()
    ));
    assert!(inputs[3].len() == b"ProgramDerivedAddress".len());
}
