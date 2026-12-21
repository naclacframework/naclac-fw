//! Kani proofs for `src/event/frame.rs`.

use super::*;

/// `finish` returns the exact concatenation of pushed bytes and zeros.
#[kani::proof]
#[kani::unwind(9)]
fn prove_event_frame_bytes_are_exact_concatenation() {
    let disc: [u8; 3] = kani::any();
    let payload: [u8; 4] = kani::any();
    let mut frame = EventFrame::<8>::new();
    frame.push(&disc);
    frame.push(&payload);
    frame.push_zeros(1);
    let out = frame.finish();
    assert!(out.len() == 8);
    let mut i = 0;
    while i < 3 {
        assert!(out[i] == disc[i]);
        i += 1;
    }
    while i < 7 {
        assert!(out[i] == payload[i - 3]);
        i += 1;
    }
    assert!(out[7] == 0);
}

/// In-bounds pushes advance `len` without panicking.
#[kani::proof]
fn prove_event_frame_in_bounds_pushes_succeed() {
    let a: usize = kani::any();
    let b: usize = kani::any();
    kani::assume(a <= 8 && b <= 8 - a);
    let bytes = [0u8; 8];
    let mut frame = EventFrame::<8>::new();
    frame.push(&bytes[..a]);
    frame.push_zeros(b);
    assert!(frame.len == a + b);
}

/// A push that would overflow the buffer panics instead of writing past it.
#[kani::proof]
#[kani::should_panic]
fn prove_event_frame_overflowing_push_panics() {
    let a: usize = kani::any();
    let b: usize = kani::any();
    kani::assume(a <= 8 && b <= 16 && a + b > 8);
    let bytes = [0u8; 8];
    let mut frame = EventFrame::<8>::new();
    frame.push(&bytes[..a]);
    frame.push_zeros(b);
}

/// `finish` refuses to expose a frame with any unwritten byte.
#[kani::proof]
#[kani::should_panic]
fn prove_event_frame_finish_rejects_incomplete_frame() {
    let n: usize = kani::any();
    kani::assume(n < 8);
    let mut frame = EventFrame::<8>::new();
    frame.push_zeros(n);
    let _ = frame.finish();
}
