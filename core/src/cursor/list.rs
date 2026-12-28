//! Finds the runtime's list of account records (SIMD-0449), which follows the program id.

/// The first entry of the list, at the first 8-byte boundary after the program id. Each entry is
/// the address of one account's record.
///
/// # Safety
///
/// `program_id` must point at the 32-byte program id in the loader's input buffer.
#[inline(always)]
pub(crate) unsafe fn list_start(program_id: *const u8) -> *const *mut u8 {
    const BOUNDARY: usize = 8;
    const PAST_ID: usize = 32 + BOUNDARY - 1;
    // Rounding the address itself costs fewer compute units than offsetting the pointer.
    let address = program_id.expose_provenance().wrapping_add(PAST_ID) & !(BOUNDARY - 1);
    core::ptr::with_exposed_provenance(address)
}
