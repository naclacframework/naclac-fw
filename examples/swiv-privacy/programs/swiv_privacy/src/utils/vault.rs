//! Token movements in and out of a pool's PDA-owned vault, and closing the
//! pool's accounts once it holds no entitlements.

use {
    crate::{errors::CustomError, state::Pool},
    naclac_lang::prelude::*,
};

/// Transfers `amount` from the user's token account into the pool vault,
/// signed by the user.
pub fn deposit(
    token_program: &Program<Token>,
    from: &mut Account<TokenAccount>,
    mint: &Account<Mint>,
    vault: &mut Account<TokenAccount>,
    user: &Signer,
    amount: u64,
) -> Result {
    let decimals = mint.decimals();

    token_program.transfer_checked(
        TransferCheckedAccounts {
            from,
            mint,
            to: vault,
            authority: user,
        },
        amount,
        decimals,
    )
}

/// Transfers `amount` out of the pool vault to `to`, signed by the pool PDA.
/// Fails when the vault holds less than `amount`.
pub fn pay_from_vault(
    token_program: &Program<Token>,
    pool: &Account<Pool>,
    vault: &mut Account<TokenAccount>,
    mint: &Account<Mint>,
    to: &mut Account<TokenAccount>,
    amount: u64,
) -> Result {
    require!(
        amount <= vault.amount(),
        CustomError::InsufficientLiquidity
    );
    if amount == 0 {
        return Ok(());
    }

    let decimals = mint.decimals();

    pool.with_signer_seeds(|signer| {
        token_program.transfer_checked_signed(
            TransferCheckedAccounts {
                from: vault,
                mint,
                to,
                authority: pool,
            },
            amount,
            decimals,
            signer,
        )
    })
}

/// Sends every token left in the vault to the treasury, then closes the vault
/// and returns its rent to `rent_to`.
pub fn empty_vault(
    token_program: &Program<Token>,
    pool: &Account<Pool>,
    vault: &mut Account<TokenAccount>,
    mint: &Account<Mint>,
    treasury: &mut Account<TokenAccount>,
    rent_to: &mut Signer,
) -> Result {
    let remaining = vault.amount();
    pay_from_vault(token_program, pool, vault, mint, treasury, remaining)?;

    pool.with_signer_seeds(|signer| {
        token_program.close_account_signed(
            CloseAccountAccounts {
                account: vault,
                destination: rent_to,
                authority: pool,
            },
            signer,
        )
    })
}

/// Closes the program-owned pool account and returns its rent to `rent_to`.
/// Must run after every CPI that signs as the pool.
pub fn close_pool_account(pool: &mut Account<Pool>, rent_to: &Signer) -> Result {
    let info = pool.to_unchecked_account();
    require!(info.owner() == crate::ID, CustomError::Unauthorized);

    let lamports = info.lamports()?;
    rent_to.to_unchecked_account().add_lamports(lamports)?;
    info.sub_lamports(lamports)?;
    pool.to_cpi_handle_mut().resize(0)?;

    let mut view = info.view;
    // SAFETY: the account is owned by this program, holds no lamports and no
    // data, and nothing reads it after this point in the instruction.
    unsafe {
        view.assign(SYSTEM_PROGRAM_ID.as_address());
    }

    Ok(())
}
