//! Creates the native (wrapped SOL) mint of each token program an instance has
//! loaded. A token program that is not loaded gets no mint.

use {
    crate::convert::to_napi_err,
    litesvm::LiteSVM,
    napi::bindgen_prelude::Result,
    solana_account::Account,
    solana_address::Address,
    solana_rent::Rent,
};

const SPL_TOKEN_PROGRAM_ID: Address =
    Address::from_str_const("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
const SPL_TOKEN_2022_PROGRAM_ID: Address =
    Address::from_str_const("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
const WRAPPED_SOL_MINT: Address =
    Address::from_str_const("So11111111111111111111111111111111111111112");
const WRAPPED_SOL_MINT_2022: Address =
    Address::from_str_const("9pan9bMn5HatX4EJdBwg9VgCa7Uz5HL8N1m5D3NdXejP");

const MINT_LEN: usize = 82;
const MINT_DECIMALS_OFFSET: usize = 44;
const MINT_IS_INITIALIZED_OFFSET: usize = 45;
const NATIVE_DECIMALS: u8 = 9;

fn create_native_mint(svm: &mut LiteSVM, mint: Address, token_program: Address) -> Result<()> {
    let mut data = vec![0u8; MINT_LEN];
    data[MINT_DECIMALS_OFFSET] = NATIVE_DECIMALS;
    data[MINT_IS_INITIALIZED_OFFSET] = 1;
    let account = Account {
        lamports: svm.get_sysvar::<Rent>().minimum_balance(MINT_LEN),
        data,
        owner: token_program,
        executable: false,
        rent_epoch: 0,
    };
    svm.set_account(mint, account).map_err(to_napi_err)
}

pub(crate) fn add_native_mints(svm: &mut LiteSVM) -> Result<()> {
    let mints = [
        (WRAPPED_SOL_MINT, SPL_TOKEN_PROGRAM_ID),
        (WRAPPED_SOL_MINT_2022, SPL_TOKEN_2022_PROGRAM_ID),
    ];
    for (mint, token_program) in mints {
        if svm.accounts_db().inner.contains_key(&token_program) {
            create_native_mint(svm, mint, token_program)?;
        }
    }
    Ok(())
}
