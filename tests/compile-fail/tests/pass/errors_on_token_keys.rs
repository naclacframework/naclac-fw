#![allow(unexpected_cfgs)]
// Every kind of key of `mint` and `token` that takes `@ Error`, on declared accounts and on the
// items of a list.
use naclac_lang::prelude::*;

declare_id!("11111111111111111111111111111111");

const ALLOWED: [u16; 1] = [TOKEN_METADATA_EXTENSION_TYPE];

#[error_code]
pub enum MyError {
    /// The account does not match.
    Mismatch,
    /// The account has an extension this program does not accept.
    Extension,
}

#[derive(Accounts)]
pub struct Check {
    pub authority: Signer,

    #[account(mint(
        decimals = 6 @ MyError::Mismatch,
        authority = None @ MyError::Mismatch,
        freeze_authority = None @ MyError::Mismatch,
        token_program = token_program @ MyError::Mismatch,
        non_transferable @ MyError::Extension,
        default_account_state = AccountState::Initialized @ MyError::Extension,
        permanent_delegate = None,
        interest_bearing(rate_authority = authority @ MyError::Extension),
        allowed_extensions = ALLOWED @ MyError::Extension
    ))]
    pub mint: InterfaceAccount<Mint>,

    #[account(token(
        mint = mint @ MyError::Mismatch,
        authority = authority @ MyError::Mismatch,
        delegate = None @ MyError::Mismatch,
        close_authority = None @ MyError::Mismatch,
        immutable_owner @ MyError::Extension
    ))]
    pub vault: InterfaceAccount<TokenAccount>,

    pub token_program: Interface<TokenInterface>,

    #[account(mint(
        decimals = 6 @ MyError::Mismatch,
        allowed_extensions = ALLOWED @ MyError::Extension
    ))]
    pub rest: Remaining<InterfaceAccount<Mint>>,
}

fn main() {}
