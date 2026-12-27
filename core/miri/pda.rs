//! Miri tests for `src/pda/hash.rs`: the view over the initialized hash-input slots, and the
//! bump byte rewritten between reads. The hashes themselves are not run here.

use crate::{
    addr::Address,
    pda::hash::{empty_slots, PdaHashInputs},
};

#[test]
fn the_view_reads_every_slot_after_the_inputs_are_built() {
    let program_id = Address::new_from_array([4u8; 32]);
    let seeds: [&[u8]; 3] = [b"one", b"", b"three"];
    let mut slots = empty_slots();
    let mut bump = 200;
    let inputs = PdaHashInputs::new(&mut slots, &seeds, &mut bump, &program_id);
    let view = inputs.as_slice();
    assert!(view.len() == 6);
    assert!(view[0] == b"one" && view[1].is_empty() && view[2] == b"three");
    assert!(view[3] == [200] && view[4] == [4u8; 32]);
    assert!(view[5] == b"ProgramDerivedAddress");
}

#[test]
fn a_rewritten_bump_reads_back_each_new_value() {
    let program_id = Address::new_from_array([4u8; 32]);
    let mut slots = empty_slots();
    let mut first = 255;
    let mut inputs = PdaHashInputs::new(&mut slots, &[b"seed"], &mut first, &program_id);
    for bump in (0..=u8::MAX).rev() {
        inputs.set_bump(bump);
        let view = inputs.as_slice();
        assert!(view[0] == b"seed" && view[1] == [bump]);
        assert!(view[2] == [4u8; 32]);
    }
}

#[test]
fn the_most_seeds_leave_the_last_slot_in_bounds() {
    let program_id = Address::new_from_array([4u8; 32]);
    let seeds: [&[u8]; 15] = [b"s"; 15];
    let mut slots = empty_slots();
    let mut bump = 9;
    let inputs = PdaHashInputs::new(&mut slots, &seeds, &mut bump, &program_id);
    let view = inputs.as_slice();
    assert!(view.len() == 18 && view[15] == [9] && view[17] == b"ProgramDerivedAddress");
}
