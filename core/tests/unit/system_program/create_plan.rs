//! Unit tests for `src/system_program/create_plan.rs`.

use super::CreatePlan;

#[test]
fn an_empty_target_gets_create_account_funded_by_the_payer() {
    let plan = CreatePlan::new(0, 500);
    assert!(plan == CreatePlan::plain(500));
    assert!(plan.discriminant == 0 && plan.amount == 500 && plan.payer_funds);
    assert!(plan.accounts('p', 'n') == (['p', 'n'], 2));
}

#[test]
fn a_target_short_of_the_balance_gets_the_shortfall_from_the_payer() {
    let plan = CreatePlan::new(200, 500);
    assert!(plan.discriminant == 13 && plan.amount == 300 && plan.payer_funds);
    assert!(plan.accounts('p', 'n') == (['n', 'p'], 2));
}

#[test]
fn a_target_that_already_holds_the_balance_needs_no_payer() {
    for current in [500, 501, u64::MAX] {
        let plan = CreatePlan::new(current, 500);
        assert!(plan.discriminant == 13 && plan.amount == 0 && !plan.payer_funds);
        assert!(plan.accounts('p', 'n').1 == 1 && plan.accounts('p', 'n').0[0] == 'n');
    }
}

#[test]
fn the_data_is_the_discriminant_amount_space_and_owner() {
    let data = CreatePlan::new(200, 500).data(64, &[7u8; 32]);
    assert!(data[0..4] == 13u32.to_le_bytes());
    assert!(data[4..12] == 300u64.to_le_bytes());
    assert!(data[12..20] == 64u64.to_le_bytes());
    assert!(data[20..52] == [7u8; 32]);
}

#[cfg(not(feature = "pinocchio"))]
#[test]
fn plain_create_account_data_is_what_the_system_interface_builds() {
    let from = solana_address::Address::new_from_array([1; 32]);
    let to = solana_address::Address::new_from_array([2; 32]);
    let owner = solana_address::Address::new_from_array([3; 32]);
    let built = solana_system_interface::instruction::create_account(&from, &to, 500, 64, &owner);
    assert!(CreatePlan::plain(500).data(64, owner.as_array())[..] == built.data[..]);
}
