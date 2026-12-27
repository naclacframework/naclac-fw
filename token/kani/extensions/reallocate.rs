//! Kani proofs for the instruction encoding of `src/extensions/reallocate.rs`.

use super::*;

fn any_type() -> AccountExtensionType {
    match kani::any::<u8>() % 4 {
        0 => AccountExtensionType::ConfidentialTransferAccount,
        1 => AccountExtensionType::MemoTransfer,
        2 => AccountExtensionType::CpiGuard,
        _ => AccountExtensionType::ConfidentialTransferFeeAmount,
    }
}

/// Up to four types are encoded after the discriminator, two bytes each, and more are refused.
#[kani::proof]
#[kani::unwind(11)]
fn prove_instruction_data_layout() {
    let types = [any_type(), any_type(), any_type(), any_type(), any_type()];
    let count: usize = kani::any();
    kani::assume(count <= types.len());

    match instruction_data(&types[..count]) {
        Ok((data, len)) => {
            assert!(count <= 4);
            assert!(len == 1 + 2 * count);
            assert!(data[0] == REALLOCATE);
            let index: usize = kani::any();
            kani::assume(index < count);
            let value = u16::from_le_bytes([data[1 + 2 * index], data[2 + 2 * index]]);
            assert!(value == types[index] as u16);
        }
        Err(_) => assert!(count == 5),
    }
}
