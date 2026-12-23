//! Miri tests for the account copies of `src/cpi/solana.rs` and the borrow the zero-copy wrappers
//! hold. The accounts need `'static` data, which the test helper leaks, so the workflow runs this
//! module with leak checking off.

#[cfg(feature = "bytemuck")]
#[path = "../tests/unit/wrappers/data_borrow.rs"]
mod held_borrow;

#[cfg(not(feature = "pinocchio"))]
mod paired {
    use crate::{
        cpi::{invoke_signed_paired, invoke_signed_paired_slice, CpiAccount, SignerSeeds},
        prelude::ToCpiHandle,
        unchecked_account::tests::account_with,
    };

    #[test]
    fn a_paired_cpi_copies_the_account_infos_without_dropping_them() {
        let program = account_with(false, false, true, 1);
        let other = account_with(false, true, false, 2);
        let accounts = [CpiAccount {
            handle: other.to_cpi_handle(),
            is_signer: false,
            is_writable: true,
        }];
        let seeds = SignerSeeds::new([b"seed".as_ref()]);
        let signers = [seeds.signer()];
        let result = invoke_signed_paired(program.to_cpi_handle(), &accounts, &[], &signers);
        assert!(result.is_ok());
    }

    #[test]
    fn a_paired_cpi_with_no_accounts_runs() {
        let program = account_with(false, false, true, 1);
        let result = invoke_signed_paired_slice(program.to_cpi_handle(), &[], &[], &[]);
        assert!(result.is_ok());
    }
}
