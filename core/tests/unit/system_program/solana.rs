//! Unit tests for `src/system_program/solana.rs`.

use super::*;

#[test]
fn the_transfer_data_is_what_the_system_interface_builds() {
    let from = solana_address::Address::new_from_array([1; 32]);
    let to = solana_address::Address::new_from_array([2; 32]);
    for lamports in [0u64, 1, 0x0102_0304_0506_0708, u64::MAX] {
        let built = solana_system_interface::instruction::transfer(&from, &to, lamports);
        assert!(transfer_data(lamports)[..] == built.data[..]);
    }
}
