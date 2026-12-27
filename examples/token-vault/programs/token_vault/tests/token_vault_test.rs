mod fixed_keys;
mod lifecycle;

use naclac_client::utils::TOKEN_PROGRAM_ID;

#[test]
fn test_token_vault_lifecycle() {
    lifecycle::run_lifecycle_test(TOKEN_PROGRAM_ID);
}
